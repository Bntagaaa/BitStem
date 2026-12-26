import 'package:flutter/material.dart';

import '../models/stem_models.dart';
import '../theme/studio_theme.dart';

class ExportSheet extends StatefulWidget {
  const ExportSheet({
    super.key,
    required this.stemMode,
    required this.onExport,
  });

  final StemMode stemMode;
  final void Function(ExportFormat format, ExportTarget target) onExport;

  @override
  State<ExportSheet> createState() => _ExportSheetState();
}

class _ExportSheetState extends State<ExportSheet> {
  ExportFormat _format = ExportFormat.wav16;
  ExportTarget _target = ExportTarget.individualStems;

  @override
  Widget build(BuildContext context) {
    final stemDesc = widget.stemMode == StemMode.twoStem
        ? 'Vocals + Instrumental'
        : 'Vocals + Drums + Bass + Other';

    return SafeArea(
      child: Padding(
        padding: const EdgeInsets.fromLTRB(20, 16, 20, 24),
        child: Column(
          mainAxisSize: MainAxisSize.min,
          crossAxisAlignment: CrossAxisAlignment.start,
          children: [
            const Text(
              'Export Audio',
              style: TextStyle(fontSize: 18, fontWeight: FontWeight.w700),
            ),
            const SizedBox(height: 16),
            const Text(
              'Target',
              style: TextStyle(fontSize: 12, color: StudioTheme.textSecondary),
            ),
            const SizedBox(height: 8),
            SegmentedButton<ExportTarget>(
              segments: [
                ButtonSegment(
                  value: ExportTarget.individualStems,
                  label: Text('Stems ($stemDesc)'),
                  icon: const Icon(Icons.layers_rounded),
                ),
                const ButtonSegment(
                  value: ExportTarget.customMix,
                  label: Text('Custom Mix'),
                  icon: Icon(Icons.tune_rounded),
                ),
              ],
              selected: {_target},
              onSelectionChanged: (s) => setState(() => _target = s.first),
            ),
            const SizedBox(height: 16),
            const Text(
              'Format',
              style: TextStyle(fontSize: 12, color: StudioTheme.textSecondary),
            ),
            const SizedBox(height: 8),
            Wrap(
              spacing: 8,
              runSpacing: 8,
              children: [
                for (final fmt in ExportFormat.values)
                  ChoiceChip(
                    label: Text(switch (fmt) {
                      ExportFormat.wav16 => 'WAV 16-bit',
                      ExportFormat.wav24 => 'WAV 24-bit',
                      ExportFormat.flac => 'FLAC (Lossless)',
                      ExportFormat.mp3 => 'MP3',
                    }),
                    selected: _format == fmt,
                    onSelected: (_) => setState(() => _format = fmt),
                  ),
              ],
            ),
            const SizedBox(height: 20),
            SizedBox(
              width: double.infinity,
              child: FilledButton.icon(
                onPressed: () {
                  Navigator.pop(context);
                  widget.onExport(_format, _target);
                },
                icon: const Icon(Icons.file_download_rounded),
                label: const Text('Export'),
              ),
            ),
          ],
        ),
      ),
    );
  }
}
