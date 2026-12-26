import 'dart:convert';
import 'dart:ffi' as ffi;
import 'dart:io';

import 'package:ffi/ffi.dart';

import '../models/stem_models.dart';

typedef _VersionNative = ffi.Pointer<Utf8> Function();
typedef _VersionDart = ffi.Pointer<Utf8> Function();

typedef _JsonNoArgNative = ffi.Pointer<Utf8> Function();
typedef _JsonNoArgDart = ffi.Pointer<Utf8> Function();

typedef _ExtractIdNative = ffi.Pointer<Utf8> Function(ffi.Pointer<Utf8>);
typedef _ExtractIdDart = ffi.Pointer<Utf8> Function(ffi.Pointer<Utf8>);

typedef _FreeStringNative = ffi.Void Function(ffi.Pointer<Utf8>);
typedef _FreeStringDart = void Function(ffi.Pointer<Utf8>);

/// Thin Dart FFI wrapper over `libbitstem_core`.
///
/// Gracefully reports unavailable when running UI-only tests or before the
/// native Rust library has been compiled for the current platform.
class NativeBridge {
  NativeBridge._();

  static final NativeBridge instance = NativeBridge._();

  ffi.DynamicLibrary? _lib;
  bool _attempted = false;

  bool get isNativeLoaded {
    _ensureLoaded();
    return _lib != null;
  }

  void _ensureLoaded() {
    if (_attempted) return;
    _attempted = true;
    try {
      if (Platform.isLinux || Platform.isAndroid) {
        _lib = ffi.DynamicLibrary.open('libbitstem_core.so');
      } else if (Platform.isMacOS) {
        _lib = ffi.DynamicLibrary.open('libbitstem_core.dylib');
      } else if (Platform.isWindows) {
        _lib = ffi.DynamicLibrary.open('bitstem_core.dll');
      } else if (Platform.isIOS) {
        _lib = ffi.DynamicLibrary.process();
      }
    } catch (_) {
      _lib = null;
    }
  }

  String coreVersion() {
    _ensureLoaded();
    final lib = _lib;
    if (lib == null) return '0.1.0 (UI preview)';
    try {
      final fn = lib.lookupFunction<_VersionNative, _VersionDart>('bitstem_version');
      return fn().toDartString();
    } catch (_) {
      return '0.1.0';
    }
  }

  ModelStatus inspectModel() {
    _ensureLoaded();
    final lib = _lib;
    if (lib == null) {
      return const ModelStatus(availability: ModelAvailability.missing);
    }
    try {
      final statusFn =
          lib.lookupFunction<_JsonNoArgNative, _JsonNoArgDart>('bitstem_model_status_json');
      final freeFn = lib.lookupFunction<_FreeStringNative, _FreeStringDart>('bitstem_free_string');
      final ptr = statusFn();
      final jsonStr = ptr.toDartString();
      freeFn(ptr);

      final map = jsonDecode(jsonStr) as Map<String, dynamic>;
      if (map['state'] == 'ready') {
        return ModelStatus(
          availability: ModelAvailability.ready,
          progress: 1.0,
          downloadedMb: 25.6,
          totalMb: 25.6,
          detectedFromBitChord: map['origin'] == 'bit_chord_cache',
          path: map['path'] as String?,
        );
      }
      return ModelStatus(
        availability: ModelAvailability.missing,
        path: map['target_path'] as String?,
      );
    } catch (_) {
      return const ModelStatus(availability: ModelAvailability.missing);
    }
  }

  String? extractYouTubeId(String input) {
    final trimmed = input.trim();
    _ensureLoaded();
    final lib = _lib;
    if (lib != null) {
      try {
        final extractFn = lib
            .lookupFunction<_ExtractIdNative, _ExtractIdDart>('bitstem_extract_youtube_id');
        final freeFn =
            lib.lookupFunction<_FreeStringNative, _FreeStringDart>('bitstem_free_string');
        final arg = trimmed.toNativeUtf8();
        final res = extractFn(arg);
        calloc.free(arg);
        if (res == ffi.nullptr) return null;
        final id = res.toDartString();
        freeFn(res);
        return id;
      } catch (_) {
        // Fallback to pure Dart regex below.
      }
    }

    final rawId = RegExp(r'^[A-Za-z0-9_-]{11}$');
    if (rawId.hasMatch(trimmed)) return trimmed;
    final uri = Uri.tryParse(trimmed);
    if (uri == null) return null;
    final host = uri.host.toLowerCase();
    if (host == 'youtu.be' && uri.pathSegments.isNotEmpty) {
      final candidate = uri.pathSegments.first;
      return rawId.hasMatch(candidate) ? candidate : null;
    }
    if (host.endsWith('youtube.com')) {
      final v = uri.queryParameters['v'];
      if (v != null && rawId.hasMatch(v)) return v;
      if (uri.pathSegments.length >= 2 &&
          const {'shorts', 'embed', 'live', 'v'}.contains(uri.pathSegments.first)) {
        final candidate = uri.pathSegments[1];
        return rawId.hasMatch(candidate) ? candidate : null;
      }
    }
    return null;
  }
}
