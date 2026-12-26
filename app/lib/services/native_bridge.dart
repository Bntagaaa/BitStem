import 'dart:convert';
import 'dart:ffi' as ffi;
import 'dart:io';

import 'package:ffi/ffi.dart';

import '../models/stem_models.dart';

typedef _VersionNative = ffi.Pointer<Utf8> Function();
typedef _VersionDart = ffi.Pointer<Utf8> Function();

typedef _NoArgI32Native = ffi.Int32 Function();
typedef _NoArgI32Dart = int Function();

typedef _I32ArgNative = ffi.Int32 Function(ffi.Int32);
typedef _I32ArgDart = int Function(int);

typedef _F32ArgNative = ffi.Int32 Function(ffi.Float);
typedef _F32ArgDart = int Function(double);

typedef _GainsNative = ffi.Int32 Function(ffi.Float, ffi.Float, ffi.Float, ffi.Float);
typedef _GainsDart = int Function(double, double, double, double);

typedef _JsonNoArgNative = ffi.Pointer<Utf8> Function();
typedef _JsonNoArgDart = ffi.Pointer<Utf8> Function();

typedef _StrToJsonNative = ffi.Pointer<Utf8> Function(ffi.Pointer<Utf8>);
typedef _StrToJsonDart = ffi.Pointer<Utf8> Function(ffi.Pointer<Utf8>);

typedef _StrToI32Native = ffi.Int32 Function(ffi.Pointer<Utf8>);
typedef _StrToI32Dart = int Function(ffi.Pointer<Utf8>);

typedef _StartJobNative = ffi.Int32 Function(
  ffi.Pointer<Utf8>,
  ffi.Pointer<Utf8>,
  ffi.Pointer<Utf8>,
  ffi.Pointer<Utf8>,
);
typedef _StartJobDart = int Function(
  ffi.Pointer<Utf8>,
  ffi.Pointer<Utf8>,
  ffi.Pointer<Utf8>,
  ffi.Pointer<Utf8>,
);

typedef _ExportJobNative = ffi.Pointer<Utf8> Function(
  ffi.Pointer<Utf8>,
  ffi.Pointer<Utf8>,
  ffi.Pointer<Utf8>,
  ffi.Pointer<Utf8>,
  ffi.Pointer<Utf8>,
  ffi.Float,
  ffi.Float,
  ffi.Float,
  ffi.Float,
);
typedef _ExportJobDart = ffi.Pointer<Utf8> Function(
  ffi.Pointer<Utf8>,
  ffi.Pointer<Utf8>,
  ffi.Pointer<Utf8>,
  ffi.Pointer<Utf8>,
  ffi.Pointer<Utf8>,
  double,
  double,
  double,
  double,
);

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
      if (Platform.isLinux) {
        try {
          _lib = ffi.DynamicLibrary.open('libbitstem_core.so');
        } catch (_) {
          final exeDir = File(Platform.resolvedExecutable).parent.path;
          _lib = ffi.DynamicLibrary.open('$exeDir/lib/libbitstem_core.so');
        }
      } else if (Platform.isAndroid) {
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

  String _consumeString(ffi.DynamicLibrary lib, ffi.Pointer<Utf8> ptr) {
    final freeFn = lib.lookupFunction<_FreeStringNative, _FreeStringDart>('bitstem_free_string');
    if (ptr == ffi.nullptr) return '';
    final out = ptr.toDartString();
    freeFn(ptr);
    return out;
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
      final jsonStr = _consumeString(lib, statusFn());
      final map = jsonDecode(jsonStr) as Map<String, dynamic>;
      final state = map['state'] as String?;
      if (state == 'ready') {
        return ModelStatus(
          availability: ModelAvailability.ready,
          progress: 1.0,
          downloadedMb: 25.6,
          totalMb: 25.6,
          detectedFromBitChord: map['origin'] == 'bit_chord_cache',
          path: map['path'] as String?,
        );
      }
      if (state == 'downloading') {
        final downloaded = (map['downloaded'] as num?)?.toDouble() ?? 0.0;
        final total = (map['total'] as num?)?.toDouble() ?? 26844182.0;
        final progress = (map['progress'] as num?)?.toDouble() ?? 0.0;
        return ModelStatus(
          availability: ModelAvailability.downloading,
          progress: progress,
          downloadedMb: downloaded / (1024 * 1024),
          totalMb: total / (1024 * 1024),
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

  int startModelDownload() {
    _ensureLoaded();
    final lib = _lib;
    if (lib == null) return -1;
    try {
      final fn = lib.lookupFunction<_NoArgI32Native, _NoArgI32Dart>('bitstem_download_model');
      return fn();
    } catch (_) {
      return -1;
    }
  }

  String? extractYouTubeId(String input) {
    final trimmed = input.trim();
    _ensureLoaded();
    final lib = _lib;
    if (lib != null) {
      try {
        final extractFn =
            lib.lookupFunction<_StrToJsonNative, _StrToJsonDart>('bitstem_extract_youtube_id');
        final arg = trimmed.toNativeUtf8();
        final res = extractFn(arg);
        calloc.free(arg);
        if (res == ffi.nullptr) return null;
        return _consumeString(lib, res);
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

  List<SearchResultItem> searchYouTube(String query) {
    _ensureLoaded();
    final lib = _lib;
    if (lib == null) return const [];
    try {
      final fn =
          lib.lookupFunction<_StrToJsonNative, _StrToJsonDart>('bitstem_search_youtube_json');
      final arg = query.toNativeUtf8();
      final res = fn(arg);
      calloc.free(arg);
      final jsonStr = _consumeString(lib, res);
      final list = jsonDecode(jsonStr) as List<dynamic>;
      return list.whereType<Map<String, dynamic>>().map((item) {
        return SearchResultItem(
          videoId: (item['video_id'] as String?) ?? '',
          title: (item['title'] as String?) ?? 'Unknown Title',
          artist: (item['artist'] as String?) ?? 'Unknown Artist',
          durationText: item['duration_text'] as String?,
          thumbnailUrl: item['thumbnail_url'] as String?,
        );
      }).toList();
    } catch (_) {
      return const [];
    }
  }

  bool startJob({
    required String jobId,
    required String title,
    required JobSourceKind sourceKind,
    required String sourceRef,
  }) {
    _ensureLoaded();
    final lib = _lib;
    if (lib == null) return false;
    try {
      final fn = lib.lookupFunction<_StartJobNative, _StartJobDart>('bitstem_start_job');
      final idPtr = jobId.toNativeUtf8();
      final titlePtr = title.toNativeUtf8();
      final kindPtr =
          (sourceKind == JobSourceKind.youTube ? 'youtube' : 'local_file').toNativeUtf8();
      final refPtr = sourceRef.toNativeUtf8();
      final code = fn(idPtr, titlePtr, kindPtr, refPtr);
      calloc.free(idPtr);
      calloc.free(titlePtr);
      calloc.free(kindPtr);
      calloc.free(refPtr);
      return code == 1;
    } catch (_) {
      return false;
    }
  }

  Map<String, dynamic>? jobStatus(String jobId) {
    _ensureLoaded();
    final lib = _lib;
    if (lib == null) return null;
    try {
      final fn = lib.lookupFunction<_StrToJsonNative, _StrToJsonDart>('bitstem_job_status_json');
      final arg = jobId.toNativeUtf8();
      final res = fn(arg);
      calloc.free(arg);
      final jsonStr = _consumeString(lib, res);
      if (jsonStr.isEmpty || jsonStr == '{}') return null;
      return jsonDecode(jsonStr) as Map<String, dynamic>;
    } catch (_) {
      return null;
    }
  }

  bool cancelJob(String jobId) {
    _ensureLoaded();
    final lib = _lib;
    if (lib == null) return false;
    try {
      final fn = lib.lookupFunction<_StrToI32Native, _StrToI32Dart>('bitstem_cancel_job');
      final arg = jobId.toNativeUtf8();
      final code = fn(arg);
      calloc.free(arg);
      return code == 1;
    } catch (_) {
      return false;
    }
  }

  bool playerLoad(String jobId) {
    _ensureLoaded();
    final lib = _lib;
    if (lib == null) return false;
    try {
      final fn = lib.lookupFunction<_StrToI32Native, _StrToI32Dart>('bitstem_player_load');
      final arg = jobId.toNativeUtf8();
      final code = fn(arg);
      calloc.free(arg);
      return code == 1;
    } catch (_) {
      return false;
    }
  }

  void playerSetPlaying(bool playing) {
    _ensureLoaded();
    final lib = _lib;
    if (lib == null) return;
    try {
      final fn = lib.lookupFunction<_I32ArgNative, _I32ArgDart>('bitstem_player_set_playing');
      fn(playing ? 1 : 0);
    } catch (_) {}
  }

  void playerSeek(double fraction) {
    _ensureLoaded();
    final lib = _lib;
    if (lib == null) return;
    try {
      final fn = lib.lookupFunction<_F32ArgNative, _F32ArgDart>('bitstem_player_seek');
      fn(fraction.clamp(0.0, 1.0));
    } catch (_) {}
  }

  void playerSetGains(double drums, double bass, double other, double vocals) {
    _ensureLoaded();
    final lib = _lib;
    if (lib == null) return;
    try {
      final fn = lib.lookupFunction<_GainsNative, _GainsDart>('bitstem_player_set_gains');
      fn(drums, bass, other, vocals);
    } catch (_) {}
  }

  ({bool playing, double position}) playerState() {
    _ensureLoaded();
    final lib = _lib;
    if (lib == null) return (playing: false, position: 0.0);
    try {
      final fn = lib.lookupFunction<_JsonNoArgNative, _JsonNoArgDart>('bitstem_player_state_json');
      final jsonStr = _consumeString(lib, fn());
      final map = jsonDecode(jsonStr) as Map<String, dynamic>;
      return (
        playing: (map['playing'] as bool?) ?? false,
        position: (map['position'] as num?)?.toDouble() ?? 0.0,
      );
    } catch (_) {
      return (playing: false, position: 0.0);
    }
  }

  ({bool ok, List<String> files, String? error}) exportJob({
    required String jobId,
    required String outDir,
    required ExportFormat format,
    required StemMode mode,
    required ExportTarget target,
    required List<double> gains,
  }) {
    _ensureLoaded();
    final lib = _lib;
    if (lib == null) {
      return (ok: false, files: const <String>[], error: 'Native core library not loaded');
    }
    try {
      final fn = lib.lookupFunction<_ExportJobNative, _ExportJobDart>('bitstem_export_job');
      final idPtr = jobId.toNativeUtf8();
      final dirPtr = outDir.toNativeUtf8();
      final fmtPtr = switch (format) {
        ExportFormat.wav16 => 'wav16',
        ExportFormat.wav24 => 'wav24',
        ExportFormat.flac => 'flac',
        ExportFormat.mp3 => 'mp3',
      }
          .toNativeUtf8();
      final modePtr = (mode == StemMode.fourStem ? 'four_stem' : 'two_stem').toNativeUtf8();
      final targetPtr =
          (target == ExportTarget.customMix ? 'custom_mix' : 'individual_stems').toNativeUtf8();

      final res = fn(idPtr, dirPtr, fmtPtr, modePtr, targetPtr, gains[0], gains[1], gains[2], gains[3]);
      calloc.free(idPtr);
      calloc.free(dirPtr);
      calloc.free(fmtPtr);
      calloc.free(modePtr);
      calloc.free(targetPtr);

      final jsonStr = _consumeString(lib, res);
      final map = jsonDecode(jsonStr) as Map<String, dynamic>;
      final ok = (map['ok'] as bool?) ?? false;
      final files = (map['files'] as List<dynamic>? ?? const []).map((e) => '$e').toList();
      final error = map['error'] as String?;
      return (ok: ok, files: files, error: error);
    } catch (e) {
      return (ok: false, files: const <String>[], error: e.toString());
    }
  }
}
