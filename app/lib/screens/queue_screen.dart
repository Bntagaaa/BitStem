import 'package:flutter/material.dart';

import '../models/stem_models.dart';
import '../services/app_controller.dart';
import '../theme/studio_theme.dart';

class QueueScreen extends StatelessWidget {
  const QueueScreen({super.key, required this.controller});

  final AppController controller;

  @override
  Widget build(BuildContext context) {
    final jobs = controller.jobs;
    if (jobs.isEmpty) {
      return Center(
        child: Padding(
          padding: const EdgeInsets.all(24),
          child: Column(
            mainAxisSize: MainAxisSize.min,
            children: [
              Icon(
                Icons.queue_music_rounded,
                size: 48,
                color: StudioTheme.textSecondary.withValues(alpha: 0.6),
              ),
              const SizedBox(height: 12),
              const Text(
                'Queue is empty',
                style: TextStyle(fontSize: 16, fontWeight: FontWeight.w600),
              ),
              const SizedBox(height: 6),
              const Text(
                'Add local audio files or a YouTube track from the Import tab.',
                textAlign: TextAlign.center,
                style: TextStyle(color: StudioTheme.textSecondary),
              ),
              const SizedBox(height: 16),
              FilledButton.tonal(
                onPressed: () => controller.selectTab(0),
                child: const Text('Go to Import'),
              ),
            ],
          ),
        ),
      );
    }

    return ListView.separated(
      padding: const EdgeInsets.all(16),
      itemCount: jobs.length,
      separatorBuilder: (_, __) => const SizedBox(height: 10),
      itemBuilder: (context, index) {
        final job = jobs[index];
        final isYouTube = job.sourceKind == JobSourceKind.youTube;
        final stageLabel = switch (job.stage) {
          JobStage.queued => 'Queued',
          JobStage.downloading => 'Downloading',
          JobStage.decoding => 'Decoding',
          JobStage.separating => 'Separating stems',
          JobStage.done => 'Done',
          JobStage.error => 'Error',
          JobStage.cancelled => 'Cancelled',
        };

        return Card(
          child: Padding(
            padding: const EdgeInsets.all(14),
            child: Column(
              crossAxisAlignment: CrossAxisAlignment.start,
              children: [
                Row(
                  children: [
                    Container(
                      padding: const EdgeInsets.symmetric(horizontal: 8, vertical: 3),
                      decoration: BoxDecoration(
                        color: (isYouTube ? StudioTheme.vocals : StudioTheme.instrumental)
                            .withValues(alpha: 0.16),
                        borderRadius: BorderRadius.circular(6),
                      ),
                      child: Text(
                        isYouTube ? 'YouTube' : 'Local',
                        style: TextStyle(
                          fontSize: 11,
                          fontWeight: FontWeight.w600,
                          color: isYouTube ? StudioTheme.vocals : StudioTheme.instrumental,
                        ),
                      ),
                    ),
                    const SizedBox(width: 8),
                    Expanded(
                      child: Text(
                        job.title,
                        style: const TextStyle(fontWeight: FontWeight.w600),
                        maxLines: 1,
                        overflow: TextOverflow.ellipsis,
                      ),
                    ),
                    Text(
                      stageLabel,
                      style: const TextStyle(fontSize: 12, color: StudioTheme.textSecondary),
                    ),
                  ],
                ),
                const SizedBox(height: 10),
                ClipRRect(
                  borderRadius: BorderRadius.circular(4),
                  child: LinearProgressIndicator(
                    value: job.stage == JobStage.done ? 1.0 : job.progress,
                    minHeight: 5,
                    backgroundColor: StudioTheme.border,
                    color: job.stage == JobStage.done
                        ? StudioTheme.success
                        : job.stage == JobStage.error
                            ? StudioTheme.danger
                            : StudioTheme.instrumental,
                  ),
                ),
                if (job.stage == JobStage.error && job.error != null) ...[
                  const SizedBox(height: 8),
                  Text(
                    job.error!,
                    style: const TextStyle(fontSize: 12, color: StudioTheme.danger),
                    maxLines: 3,
                    overflow: TextOverflow.ellipsis,
                  ),
                ],
                const SizedBox(height: 10),
                Row(
                  mainAxisAlignment: MainAxisAlignment.end,
                  children: [
                    if (job.stage == JobStage.queued ||
                        job.stage == JobStage.downloading ||
                        job.stage == JobStage.separating)
                      TextButton(
                        onPressed: () => controller.cancelJob(job.id),
                        child: const Text('Cancel'),
                      ),
                    TextButton(
                      onPressed: job.stage == JobStage.done
                          ? () => controller.openInMixer(job.id)
                          : null,
                      child: Text(
                        job.stage == JobStage.done
                            ? 'Open in Mixer'
                            : job.stage == JobStage.error
                                ? 'Failed'
                                : 'Processing...',
                      ),
                    ),
                    IconButton(
                      icon: const Icon(Icons.delete_outline_rounded, size: 19),
                      onPressed: () => controller.removeJob(job.id),
                      tooltip: 'Remove',
                    ),
                  ],
                ),
              ],
            ),
          ),
        );
      },
    );
  }
}
