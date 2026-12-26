import 'package:flutter/material.dart';

import '../models/stem_models.dart';
import '../theme/studio_theme.dart';

class ModelBanner extends StatelessWidget {
  const ModelBanner({
    super.key,
    required this.status,
    required this.onDownload,
  });

  final ModelStatus status;
  final VoidCallback onDownload;

  @override
  Widget build(BuildContext context) {
    final (Color accent, IconData icon, String title, String subtitle) = switch (status.availability) {
      ModelAvailability.ready => (
          StudioTheme.success,
          Icons.verified_rounded,
          'SCNet Model Ready',
          status.detectedFromBitChord
              ? 'Detected from local BitChord cache · 100% offline'
              : 'stems_scnet_q8.onnx verified (SHA-256) · 100% offline',
        ),
      ModelAvailability.downloading => (
          StudioTheme.instrumental,
          Icons.downloading_rounded,
          'Downloading SCNet Model...',
          '${status.downloadedMb.toStringAsFixed(1)} / ${status.totalMb.toStringAsFixed(1)} MB',
        ),
      ModelAvailability.checking => (
          StudioTheme.textSecondary,
          Icons.hourglass_top_rounded,
          'Checking local model cache...',
          'Looking for BitStem and BitChord model directories',
        ),
      ModelAvailability.missing => (
          StudioTheme.drums,
          Icons.cloud_download_rounded,
          'SCNet Model Needed (~26 MB)',
          'One-time download from BitChord release (SHA-256 verified)',
        ),
    };

    return Container(
      padding: const EdgeInsets.symmetric(horizontal: 14, vertical: 10),
      decoration: BoxDecoration(
        color: StudioTheme.surface,
        borderRadius: BorderRadius.circular(12),
        border: Border.all(color: accent.withValues(alpha: 0.35)),
      ),
      child: Row(
        children: [
          Icon(icon, color: accent, size: 20),
          const SizedBox(width: 10),
          Expanded(
            child: Column(
              crossAxisAlignment: CrossAxisAlignment.start,
              mainAxisSize: MainAxisSize.min,
              children: [
                Text(
                  title,
                  style: const TextStyle(
                    fontWeight: FontWeight.w600,
                    fontSize: 13,
                    color: StudioTheme.textPrimary,
                  ),
                ),
                const SizedBox(height: 2),
                Text(
                  subtitle,
                  style: const TextStyle(
                    fontSize: 11.5,
                    color: StudioTheme.textSecondary,
                  ),
                  overflow: TextOverflow.ellipsis,
                ),
                if (status.availability == ModelAvailability.downloading) ...[
                  const SizedBox(height: 6),
                  ClipRRect(
                    borderRadius: BorderRadius.circular(4),
                    child: LinearProgressIndicator(
                      value: status.progress,
                      minHeight: 4,
                      backgroundColor: StudioTheme.border,
                      color: StudioTheme.instrumental,
                    ),
                  ),
                ],
              ],
            ),
          ),
          if (status.availability == ModelAvailability.missing) ...[
            const SizedBox(width: 10),
            FilledButton.tonal(
              onPressed: onDownload,
              style: FilledButton.styleFrom(
                backgroundColor: accent.withValues(alpha: 0.16),
                foregroundColor: accent,
                visualDensity: VisualDensity.compact,
              ),
              child: const Text('Download'),
            ),
          ],
        ],
      ),
    );
  }
}
