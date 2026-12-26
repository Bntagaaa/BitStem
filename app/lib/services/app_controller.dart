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

  void selectTab(int index) {
    _selectedTab = index;
    notifyListeners();
  }

  Future<void> downloadModel() async {
    if (_modelStatus.availability == ModelAvailability.downloading) return;
    _modelStatus = _modelStatus.copyWith(
      availability: ModelAvailability.downloading,
      progress: 0.0,
      downloadedMb: 0.0,
    );
    notifyListeners();

    for (var step = 1; step <= 10; step++) {
      await Future<void>.delayed(const Duration(milliseconds: 80));
      final p = step / 10.0;
      _modelStatus = _modelStatus.copyWith(
        progress: p,
        downloadedMb: p * _modelStatus.totalMb,
      );
      notifyListeners();
    }

    _modelStatus = _modelStatus.copyWith(
      availability: ModelAvailability.ready,
      progress: 1.0,
      downloadedMb: _modelStatus.totalMb,
    );
    notifyListeners();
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
    await Future<void>.delayed(const Duration(milliseconds: 220));
    _searchResults
      ..clear()
      ..addAll([
        SearchResultItem(
          videoId: 'dQw4w9WgXcQ',
          title: query,
          artist: 'InnerTube Search (requires native Rust runtime)',
          durationText: '3:32',
        ),
      ]);
    _isSearching = false;
    notifyListeners();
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
    notifyListeners();
  }

  void cancelJob(String id) {
    final idx = _jobs.indexWhere((j) => j.id == id);
    if (idx == -1) return;
    _jobs[idx] = _jobs[idx].copyWith(stage: JobStage.cancelled);
    notifyListeners();
  }

  void removeJob(String id) {
    _jobs.removeWhere((j) => j.id == id);
    if (_activeMixerJobId == id) _activeMixerJobId = null;
    notifyListeners();
  }

  void openInMixer(String id) {
    _activeMixerJobId = id;
    _selectedTab = 2;
    notifyListeners();
  }

  void setStemMode(StemMode mode) {
    _stemMode = mode;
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
    notifyListeners();
  }

  void togglePlayback() {
    _isPlaying = !_isPlaying;
    notifyListeners();
  }

  void seekTo(double position) {
    _playhead = position.clamp(0.0, 1.0);
    notifyListeners();
  }

  List<double> _sampleWaveform(int seed) {
    final rng = Random(seed);
    return List.generate(96, (i) {
      final env = sin(i / 96.0 * pi).abs();
      return (0.2 + rng.nextDouble() * 0.8) * (0.45 + 0.55 * env);
    });
  }
}
