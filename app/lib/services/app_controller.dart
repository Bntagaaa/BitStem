import 'dart:async';
import 'dart:isolate';
import 'dart:math';

import 'package:flutter/foundation.dart';

import '../models/stem_models.dart';
import 'native_bridge.dart';

class AppController extends ChangeNotifier {
  final NativeBridge _bridge = NativeBridge.instance;

  int _selectedTab = 0;
  ModelStatus _modelStatus = const ModelStatus(availability: ModelAvailability.checking);
  StemMode _stemMode = StemMode.twoStem;
  StemLevels _stemLevels = const StemLevels();
  final List<QueueJob> _jobs = [];
  final List<SearchResultItem> _searchResults = [];
  bool _isSearching = false;
  String? _activeMixerJobId;
  bool _isPlaying = false;
  double _playhead = 0.0;
  int _nextJobCounter = 1;

  Timer? _jobPoller;
  Timer? _playerPoller;
  Timer? _modelPoller;

  int get selectedTab => _selectedTab;
  ModelStatus get modelStatus => _modelStatus;
  StemMode get stemMode => _stemMode;
  StemLevels get stemLevels => _stemLevels;
  List<QueueJob> get jobs => List.unmodifiable(_jobs);
  List<SearchResultItem> get searchResults => List.unmodifiable(_searchResults);
  bool get isSearching => _isSearching;
  bool get isPlaying => _isPlaying;
  double get playhead => _playhead;
  String get coreVersion => _bridge.coreVersion();
  bool get isNativeLoaded => _bridge.isNativeLoaded;

  QueueJob? get activeMixerJob {
    if (_activeMixerJobId == null) {
      return _jobs.where((j) => j.stage == JobStage.done).firstOrNull;
    }
    return _jobs.where((j) => j.id == _activeMixerJobId).firstOrNull;
  }

  void initialize() {
    _modelStatus = _bridge.inspectModel();
    notifyListeners();
  }

  @override
  void dispose() {
    _jobPoller?.cancel();
    _playerPoller?.cancel();
    _modelPoller?.cancel();
    super.dispose();
  }

  void selectTab(int index) {
    _selectedTab = index;
    notifyListeners();
  }

  Future<void> downloadModel() async {
    if (_modelStatus.availability == ModelAvailability.downloading) return;
    if (!_bridge.isNativeLoaded) {
      _modelStatus = _modelStatus.copyWith(
        availability: ModelAvailability.downloading,
        progress: 0.0,
        downloadedMb: 0.0,
      );
      notifyListeners();
      return;
    }

    final code = _bridge.startModelDownload();
    if (code == 0) {
      _modelStatus = _bridge.inspectModel();
      notifyListeners();
      return;
    }

    _modelPoller?.cancel();
    _modelPoller = Timer.periodic(const Duration(milliseconds: 250), (_) {
      _modelStatus = _bridge.inspectModel();
      notifyListeners();
      if (_modelStatus.availability != ModelAvailability.downloading) {
        _modelPoller?.cancel();
        _modelPoller = null;
      }
    });
  }

  Future<void> submitYouTubeInput(String rawInput) async {
    final query = rawInput.trim();
    if (query.isEmpty) return;

    final videoId = _bridge.extractYouTubeId(query);
    if (videoId != null) {
      enqueueJob(
        title: 'YouTube Track ($videoId)',
        artist: 'YouTube',
        sourceKind: JobSourceKind.youTube,
        sourceRef: 'https://www.youtube.com/watch?v=$videoId',
      );
      _selectedTab = 1;
      notifyListeners();
      return;
    }

    _isSearching = true;
    notifyListeners();
    try {
      final results = _bridge.isNativeLoaded
          ? await Isolate.run(() => NativeBridge.instance.searchYouTube(query))
          : const <SearchResultItem>[];
      _searchResults
        ..clear()
        ..addAll(results);
    } finally {
      _isSearching = false;
      notifyListeners();
    }
  }

  void enqueueLocalFiles(List<({String name, String path})> files) {
    for (final file in files) {
      enqueueJob(
        title: file.name,
        artist: 'Local Audio',
        sourceKind: JobSourceKind.localFile,
        sourceRef: file.path,
      );
    }
    if (files.isNotEmpty) {
      _selectedTab = 1;
      notifyListeners();
    }
  }

  void enqueueJob({
    required String title,
    required String artist,
    required JobSourceKind sourceKind,
    required String sourceRef,
  }) {
    final id = 'job-${_nextJobCounter++}';
    _jobs.add(
      QueueJob(
        id: id,
        title: title,
        artist: artist,
        sourceKind: sourceKind,
        sourceRef: sourceRef,
        waveform: _sampleWaveform(id.hashCode),
      ),
    );
    _bridge.startJob(
      jobId: id,
      title: title,
      sourceKind: sourceKind,
      sourceRef: sourceRef,
    );
    _ensureJobPoller();
    notifyListeners();
  }

  void _ensureJobPoller() {
    if (_jobPoller != null || !_bridge.isNativeLoaded) return;
    _jobPoller = Timer.periodic(const Duration(milliseconds: 200), (_) {
      var anyActive = false;
      var changed = false;

      for (var i = 0; i < _jobs.length; i++) {
        final job = _jobs[i];
        if (job.stage == JobStage.done ||
            job.stage == JobStage.error ||
            job.stage == JobStage.cancelled) {
          continue;
        }
        anyActive = true;
        final status = _bridge.jobStatus(job.id);
        if (status == null) continue;

        final stage = _parseStage(status['stage'] as String?);
        final progress = (status['progress'] as num?)?.toDouble() ?? job.progress;
        final error = status['error'] as String?;
        final rawWave = status['waveform'] as List<dynamic>?;
        final waveform = (rawWave != null && rawWave.isNotEmpty)
            ? rawWave.map((e) => (e as num).toDouble()).toList()
            : job.waveform;

        if (stage != job.stage ||
            (progress - job.progress).abs() > 0.005 ||
            error != job.error ||
            waveform.length != job.waveform.length) {
          _jobs[i] = job.copyWith(
            stage: stage,
            progress: progress,
            error: error,
            waveform: waveform,
          );
          changed = true;
        }

        if (stage == JobStage.done && _activeMixerJobId == null) {
          _activeMixerJobId = job.id;
          _bridge.playerLoad(job.id);
          _pushGains();
          changed = true;
        }
      }

      if (changed) notifyListeners();
      if (!anyActive) {
        _jobPoller?.cancel();
        _jobPoller = null;
      }
    });
  }

  JobStage _parseStage(String? raw) {
    return switch (raw) {
      'downloading' => JobStage.downloading,
      'decoding' => JobStage.decoding,
      'separating' => JobStage.separating,
      'done' => JobStage.done,
      'error' => JobStage.error,
      'cancelled' => JobStage.cancelled,
      _ => JobStage.queued,
    };
  }

  void cancelJob(String id) {
    _bridge.cancelJob(id);
    final idx = _jobs.indexWhere((j) => j.id == id);
    if (idx == -1) return;
    _jobs[idx] = _jobs[idx].copyWith(stage: JobStage.cancelled);
    notifyListeners();
  }

  void removeJob(String id) {
    _bridge.cancelJob(id);
    _jobs.removeWhere((j) => j.id == id);
    if (_activeMixerJobId == id) {
      _activeMixerJobId = null;
      _isPlaying = false;
      _playhead = 0.0;
      _bridge.playerSetPlaying(false);
    }
    notifyListeners();
  }

  void openInMixer(String id) {
    final job = _jobs.where((j) => j.id == id).firstOrNull;
    if (job == null || job.stage != JobStage.done) return;
    _activeMixerJobId = id;
    _isPlaying = false;
    _playhead = 0.0;
    _bridge.playerSetPlaying(false);
    _bridge.playerLoad(id);
    _pushGains();
    _selectedTab = 2;
    notifyListeners();
  }

  void setStemMode(StemMode mode) {
    _stemMode = mode;
    _pushGains();
    notifyListeners();
  }

  void updateStemLevel(String stem, ChannelLevel level) {
    switch (stem) {
      case 'vocals':
        _stemLevels = _stemLevels.copyWith(vocals: level);
      case 'instrumental':
        _stemLevels = _stemLevels.copyWith(instrumental: level);
      case 'drums':
        _stemLevels = _stemLevels.copyWith(drums: level);
      case 'bass':
        _stemLevels = _stemLevels.copyWith(bass: level);
      case 'other':
        _stemLevels = _stemLevels.copyWith(other: level);
    }
    _pushGains();
    notifyListeners();
  }

  /// Effective linear gains in model order `[drums, bass, other, vocals]`.
  List<double> effectiveGains() {
    double stripGain(ChannelLevel s, bool anySolo) {
      if (s.muted) return 0.0;
      if (anySolo && !s.solo) return 0.0;
      return s.volume.clamp(0.0, 2.0);
    }

    if (_stemMode == StemMode.twoStem) {
      final anySolo = _stemLevels.vocals.solo || _stemLevels.instrumental.solo;
      final v = stripGain(_stemLevels.vocals, anySolo);
      final inst = stripGain(_stemLevels.instrumental, anySolo);
      return [inst, inst, inst, v];
    }

    final anySolo = _stemLevels.drums.solo ||
        _stemLevels.bass.solo ||
        _stemLevels.other.solo ||
        _stemLevels.vocals.solo;
    return [
      stripGain(_stemLevels.drums, anySolo),
      stripGain(_stemLevels.bass, anySolo),
      stripGain(_stemLevels.other, anySolo),
      stripGain(_stemLevels.vocals, anySolo),
    ];
  }

  void _pushGains() {
    final g = effectiveGains();
    _bridge.playerSetGains(g[0], g[1], g[2], g[3]);
  }

  void togglePlayback() {
    if (_activeMixerJobId == null && activeMixerJob != null) {
      _activeMixerJobId = activeMixerJob!.id;
      _bridge.playerLoad(_activeMixerJobId!);
      _pushGains();
    }
    _isPlaying = !_isPlaying;
    _bridge.playerSetPlaying(_isPlaying);

    if (_isPlaying && _bridge.isNativeLoaded) {
      _playerPoller?.cancel();
      _playerPoller = Timer.periodic(const Duration(milliseconds: 100), (_) {
        final state = _bridge.playerState();
        _playhead = state.position;
        if (!state.playing) {
          _isPlaying = false;
          _playerPoller?.cancel();
          _playerPoller = null;
        }
        notifyListeners();
      });
    } else {
      _playerPoller?.cancel();
      _playerPoller = null;
    }
    notifyListeners();
  }

  void seekTo(double position) {
    _playhead = position.clamp(0.0, 1.0);
    _bridge.playerSeek(_playhead);
    notifyListeners();
  }

  Future<String> exportActiveJob({
    required ExportFormat format,
    required ExportTarget target,
    required String outDir,
  }) async {
    final job = activeMixerJob;
    if (job == null || job.stage != JobStage.done) {
      return 'No separated track ready to export.';
    }
    final gains = effectiveGains();
    final mode = _stemMode;
    final res = await Isolate.run(
      () => NativeBridge.instance.exportJob(
        jobId: job.id,
        outDir: outDir,
        format: format,
        mode: mode,
        target: target,
        gains: gains,
      ),
    );
    if (!res.ok) {
      return 'Export failed: ${res.error ?? "unknown error"}';
    }
    return 'Saved ${res.files.length} file(s) to $outDir';
  }

  List<double> _sampleWaveform(int seed) {
    final rng = Random(seed);
    return List.generate(96, (i) {
      final env = sin(i / 96.0 * pi).abs();
      return (0.2 + rng.nextDouble() * 0.8) * (0.45 + 0.55 * env);
    });
  }
}
