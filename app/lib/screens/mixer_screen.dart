import 'dart:io';

import 'package:file_selector/file_selector.dart';
import 'package:flutter/material.dart';

import '../models/stem_models.dart';
import '../services/app_controller.dart';
import '../theme/studio_theme.dart';
import '../widgets/export_sheet.dart';
import '../widgets/waveform_view.dart';

class MixerScreen extends StatelessWidget {
  const MixerScreen({super.key, required this.controller});

  final AppController controller;

  @override
  Widget build(BuildContext context) {
    final c = controller;
    final job = c.activeMixerJob;
    final peaks = job?.waveform ??
        List.generate(96, (i) => 0.25 + 0.55 * ((i * 7 % 11) / 10.0));

    return ListView(
      padding: const EdgeInsets.all(16),
      children: [
        Wrap(
          alignment: WrapAlignment.spaceBetween,
          crossAxisAlignment: WrapCrossAlignment.center,
          spacing: 12,
          runSpacing: 10,
          children: [
            Column(
              crossAxisAlignment: CrossAxisAlignment.start,
              children: [
                Text(
                  job?.title ?? 'No track loaded',
                  style: const TextStyle(fontSize: 18, fontWeight: FontWeight.w700),
                ),
                const SizedBox(height: 2),
                Text(
                  job?.artist ?? 'Previewing studio stem mixer controls',
                  style: const TextStyle(color: StudioTheme.textSecondary, fontSize: 13),
                ),
              ],
            ),
            SegmentedButton<StemMode>(
              segments: const [
                ButtonSegment(value: StemMode.twoStem, label: Text('2-Stem')),
                ButtonSegment(value: StemMode.fourStem, label: Text('4-Stem')),
              ],
              selected: {c.stemMode},
              onSelectionChanged: (s) => c.setStemMode(s.first),
            ),
          ],
        ),
        const SizedBox(height: 16),
        WaveformView(
          peaks: peaks,
          playhead: c.playhead,
          onSeek: c.seekTo,
        ),
        const SizedBox(height: 12),
        Row(
          children: [
            FilledButton.icon(
              onPressed: c.togglePlayback,
              icon: Icon(c.isPlaying ? Icons.pause_rounded : Icons.play_arrow_rounded),
              label: Text(c.isPlaying ? 'Pause' : 'Play'),
            ),
            const SizedBox(width: 10),
            Text(
              '${(c.playhead * 100).round()}%',
              style: const TextStyle(color: StudioTheme.textSecondary, fontSize: 12),
            ),
            const Spacer(),
            FilledButton.tonalIcon(
              onPressed: () {
                showModalBottomSheet<void>(
                  context: context,
                  backgroundColor: StudioTheme.surface,
                  builder: (_) => ExportSheet(
                    stemMode: c.stemMode,
                    onExport: (format, target) async {
                      final defaultDir =
                          '${Platform.environment['HOME'] ?? '.'}/Music/BitStem';
                      final selected = await getDirectoryPath() ?? defaultDir;
                      final msg = await c.exportActiveJob(
                        format: format,
                        target: target,
                        outDir: selected,
                      );
                      if (!context.mounted) return;
                      ScaffoldMessenger.of(context).showSnackBar(
                        SnackBar(content: Text(msg)),
                      );
                    },
                  ),
                );
              },
              icon: const Icon(Icons.file_download_rounded),
              label: const Text('Export'),
            ),
          ],
        ),
        const SizedBox(height: 18),
        if (c.stemMode == StemMode.twoStem) ...[
          _StemStrip(
            label: 'Vocals',
            color: StudioTheme.vocals,
            icon: Icons.mic_rounded,
            level: c.stemLevels.vocals,
            onChanged: (l) => c.updateStemLevel('vocals', l),
          ),
          const SizedBox(height: 10),
          _StemStrip(
            label: 'Instrumental',
            color: StudioTheme.instrumental,
            icon: Icons.music_note_rounded,
            level: c.stemLevels.instrumental,
            onChanged: (l) => c.updateStemLevel('instrumental', l),
          ),
        ] else ...[
          _StemStrip(
            label: 'Vocals',
            color: StudioTheme.vocals,
            icon: Icons.mic_rounded,
            level: c.stemLevels.vocals,
            onChanged: (l) => c.updateStemLevel('vocals', l),
          ),
          const SizedBox(height: 10),
          _StemStrip(
            label: 'Drums',
            color: StudioTheme.drums,
            icon: Icons.album_rounded,
            level: c.stemLevels.drums,
            onChanged: (l) => c.updateStemLevel('drums', l),
          ),
          const SizedBox(height: 10),
          _StemStrip(
            label: 'Bass',
            color: StudioTheme.bass,
            icon: Icons.graphic_eq_rounded,
            level: c.stemLevels.bass,
            onChanged: (l) => c.updateStemLevel('bass', l),
          ),
          const SizedBox(height: 10),
          _StemStrip(
            label: 'Other',
            color: StudioTheme.other,
            icon: Icons.piano_rounded,
            level: c.stemLevels.other,
            onChanged: (l) => c.updateStemLevel('other', l),
          ),
        ],
      ],
    );
  }
}

class _StemStrip extends StatelessWidget {
  const _StemStrip({
    required this.label,
    required this.color,
    required this.icon,
    required this.level,
    required this.onChanged,
  });

  final String label;
  final Color color;
  final IconData icon;
  final ChannelLevel level;
  final ValueChanged<ChannelLevel> onChanged;

  @override
  Widget build(BuildContext context) {
    return Container(
      padding: const EdgeInsets.symmetric(horizontal: 14, vertical: 10),
      decoration: BoxDecoration(
        color: StudioTheme.surface,
        borderRadius: BorderRadius.circular(14),
        border: Border.all(color: StudioTheme.border),
      ),
      child: Row(
        children: [
          Container(
            width: 36,
            height: 36,
            decoration: BoxDecoration(
              color: color.withValues(alpha: 0.16),
              borderRadius: BorderRadius.circular(10),
            ),
            child: Icon(icon, color: color, size: 20),
          ),
          const SizedBox(width: 12),
          SizedBox(
            width: 96,
            child: Text(
              label,
              style: const TextStyle(fontWeight: FontWeight.w600),
            ),
          ),
          _ToggleChip(
            label: 'M',
            active: level.muted,
            activeColor: StudioTheme.danger,
            onTap: () => onChanged(level.copyWith(muted: !level.muted)),
          ),
          const SizedBox(width: 6),
          _ToggleChip(
            label: 'S',
            active: level.solo,
            activeColor: StudioTheme.drums,
            onTap: () => onChanged(level.copyWith(solo: !level.solo)),
          ),
          const SizedBox(width: 10),
          Expanded(
            child: SliderTheme(
              data: SliderTheme.of(context).copyWith(
                activeTrackColor: color,
                thumbColor: color,
              ),
              child: Slider(
                value: level.volume,
                min: 0.0,
                max: 1.0,
                onChanged: (v) => onChanged(level.copyWith(volume: v)),
              ),
            ),
          ),
          SizedBox(
            width: 42,
            child: Text(
              '${(level.volume * 100).round()}%',
              textAlign: TextAlign.right,
              style: const TextStyle(color: StudioTheme.textSecondary, fontSize: 12),
            ),
          ),
        ],
      ),
    );
  }
}

class _ToggleChip extends StatelessWidget {
  const _ToggleChip({
    required this.label,
    required this.active,
    required this.activeColor,
    required this.onTap,
  });

  final String label;
  final bool active;
  final Color activeColor;
  final VoidCallback onTap;

  @override
  Widget build(BuildContext context) {
    return InkWell(
      borderRadius: BorderRadius.circular(6),
      onTap: onTap,
      child: Container(
        width: 28,
        height: 28,
        alignment: Alignment.center,
        decoration: BoxDecoration(
          color: active ? activeColor.withValues(alpha: 0.22) : StudioTheme.surfaceElevated,
          borderRadius: BorderRadius.circular(6),
          border: Border.all(color: active ? activeColor : StudioTheme.border),
        ),
        child: Text(
          label,
          style: TextStyle(
            fontSize: 12,
            fontWeight: FontWeight.w700,
            color: active ? activeColor : StudioTheme.textSecondary,
          ),
        ),
      ),
    );
  }
}
