enum StemMode { twoStem, fourStem }

enum JobSourceKind { localFile, youTube }

enum JobStage {
  queued,
  downloading,
  decoding,
  separating,
  done,
  error,
  cancelled,
}

enum ExportFormat { wav16, wav24, flac, mp3 }

enum ExportTarget { individualStems, customMix }

enum ModelAvailability { checking, missing, downloading, ready }

class ModelStatus {
  const ModelStatus({
    required this.availability,
    this.progress = 0,
    this.downloadedMb = 0,
    this.totalMb = 25.6,
    this.detectedFromBitChord = false,
    this.path,
  });

  final ModelAvailability availability;
  final double progress;
  final double downloadedMb;
  final double totalMb;
  final bool detectedFromBitChord;
  final String? path;

  ModelStatus copyWith({
    ModelAvailability? availability,
    double? progress,
    double? downloadedMb,
    double? totalMb,
    bool? detectedFromBitChord,
    String? path,
  }) {
    return ModelStatus(
      availability: availability ?? this.availability,
      progress: progress ?? this.progress,
      downloadedMb: downloadedMb ?? this.downloadedMb,
      totalMb: totalMb ?? this.totalMb,
      detectedFromBitChord: detectedFromBitChord ?? this.detectedFromBitChord,
      path: path ?? this.path,
    );
  }
}

class SearchResultItem {
  const SearchResultItem({
    required this.videoId,
    required this.title,
    required this.artist,
    this.durationText,
    this.thumbnailUrl,
  });

  final String videoId;
  final String title;
  final String artist;
  final String? durationText;
  final String? thumbnailUrl;
}

class ChannelLevel {
  const ChannelLevel({
    this.volume = 1.0,
    this.muted = false,
    this.solo = false,
  });

  final double volume;
  final bool muted;
  final bool solo;

  ChannelLevel copyWith({
    double? volume,
    bool? muted,
    bool? solo,
  }) {
    return ChannelLevel(
      volume: volume ?? this.volume,
      muted: muted ?? this.muted,
      solo: solo ?? this.solo,
    );
  }
}

class StemLevels {
  const StemLevels({
    this.vocals = const ChannelLevel(),
    this.instrumental = const ChannelLevel(),
    this.drums = const ChannelLevel(),
    this.bass = const ChannelLevel(),
    this.other = const ChannelLevel(),
  });

  final ChannelLevel vocals;
  final ChannelLevel instrumental;
  final ChannelLevel drums;
  final ChannelLevel bass;
  final ChannelLevel other;

  StemLevels copyWith({
    ChannelLevel? vocals,
    ChannelLevel? instrumental,
    ChannelLevel? drums,
    ChannelLevel? bass,
    ChannelLevel? other,
  }) {
    return StemLevels(
      vocals: vocals ?? this.vocals,
      instrumental: instrumental ?? this.instrumental,
      drums: drums ?? this.drums,
      bass: bass ?? this.bass,
      other: other ?? this.other,
    );
  }
}

class QueueJob {
  const QueueJob({
    required this.id,
    required this.title,
    required this.artist,
    required this.sourceKind,
    required this.sourceRef,
    this.stage = JobStage.queued,
    this.progress = 0.0,
    this.waveform = const [],
    this.error,
  });

  final String id;
  final String title;
  final String artist;
  final JobSourceKind sourceKind;
  final String sourceRef;
  final JobStage stage;
  final double progress;
  final List<double> waveform;
  final String? error;

  QueueJob copyWith({
    JobStage? stage,
    double? progress,
    List<double>? waveform,
    String? error,
  }) {
    return QueueJob(
      id: id,
      title: title,
      artist: artist,
      sourceKind: sourceKind,
      sourceRef: sourceRef,
      stage: stage ?? this.stage,
      progress: progress ?? this.progress,
      waveform: waveform ?? this.waveform,
      error: error ?? this.error,
    );
  }
}
