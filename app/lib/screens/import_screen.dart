import 'package:file_picker/file_picker.dart';
import 'package:flutter/material.dart';

import '../models/stem_models.dart';
import '../services/app_controller.dart';
import '../theme/studio_theme.dart';

class ImportScreen extends StatefulWidget {
  const ImportScreen({super.key, required this.controller});

  final AppController controller;

  @override
  State<ImportScreen> createState() => _ImportScreenState();
}

class _ImportScreenState extends State<ImportScreen> {
  final TextEditingController _ytController = TextEditingController();

  @override
  void dispose() {
    _ytController.dispose();
    super.dispose();
  }

  Future<void> _pickLocalFiles() async {
    final result = await FilePicker.platform.pickFiles(
      allowMultiple: true,
      type: FileType.custom,
      allowedExtensions: const ['mp3', 'wav', 'flac', 'm4a', 'ogg', 'webm', 'aac'],
    );
    if (result == null) return;
    final picked = result.files
        .where((f) => f.path != null)
        .map((f) => (name: f.name, path: f.path!))
        .toList();
    widget.controller.enqueueLocalFiles(picked);
  }

  @override
  Widget build(BuildContext context) {
    final c = widget.controller;
    return ListView(
      padding: const EdgeInsets.all(16),
      children: [
        Card(
          child: Padding(
            padding: const EdgeInsets.all(20),
            child: Column(
              crossAxisAlignment: CrossAxisAlignment.start,
              children: [
                const Row(
                  children: [
                    Icon(Icons.folder_open_rounded, color: StudioTheme.instrumental),
                    SizedBox(width: 8),
                    Text(
                      'Local Audio Files',
                      style: TextStyle(fontSize: 16, fontWeight: FontWeight.w700),
                    ),
                  ],
                ),
                const SizedBox(height: 6),
                const Text(
                  'MP3, WAV, FLAC, M4A, OGG, WebM — decoded locally and resampled to 44.1 kHz stereo.',
                  style: TextStyle(color: StudioTheme.textSecondary, fontSize: 13),
                ),
                const SizedBox(height: 14),
                SizedBox(
                  width: double.infinity,
                  child: OutlinedButton.icon(
                    onPressed: _pickLocalFiles,
                    style: OutlinedButton.styleFrom(
                      padding: const EdgeInsets.symmetric(vertical: 22),
                      side: const BorderSide(color: StudioTheme.border, width: 1.5),
                      shape: RoundedRectangleBorder(borderRadius: BorderRadius.circular(12)),
                    ),
                    icon: const Icon(Icons.upload_file_rounded),
                    label: const Text('Select Audio Files to Queue'),
                  ),
                ),
              ],
            ),
          ),
        ),
        const SizedBox(height: 14),
        Card(
          child: Padding(
            padding: const EdgeInsets.all(20),
            child: Column(
              crossAxisAlignment: CrossAxisAlignment.start,
              children: [
                const Row(
                  children: [
                    Icon(Icons.play_circle_fill_rounded, color: StudioTheme.vocals),
                    SizedBox(width: 8),
                    Text(
                      'YouTube / YT Music (BitChord InnerTube)',
                      style: TextStyle(fontSize: 16, fontWeight: FontWeight.w700),
                    ),
                  ],
                ),
                const SizedBox(height: 6),
                const Text(
                  'Paste a YouTube URL or search keywords directly via InnerTube.',
                  style: TextStyle(color: StudioTheme.textSecondary, fontSize: 13),
                ),
                const SizedBox(height: 14),
                Row(
                  children: [
                    Expanded(
                      child: TextField(
                        controller: _ytController,
                        textInputAction: TextInputAction.search,
                        onSubmitted: c.submitYouTubeInput,
                        decoration: const InputDecoration(
                          hintText: 'Paste YouTube URL or search songs...',
                          prefixIcon: Icon(Icons.search_rounded),
                        ),
                      ),
                    ),
                    const SizedBox(width: 10),
                    FilledButton(
                      onPressed: () => c.submitYouTubeInput(_ytController.text),
                      child: c.isSearching
                          ? const SizedBox(
                              width: 16,
                              height: 16,
                              child: CircularProgressIndicator(strokeWidth: 2),
                            )
                          : const Text('Go'),
                    ),
                  ],
                ),
                if (c.searchResults.isNotEmpty) ...[
                  const SizedBox(height: 16),
                  const Divider(),
                  for (final item in c.searchResults)
                    ListTile(
                      contentPadding: EdgeInsets.zero,
                      leading: Container(
                        width: 44,
                        height: 44,
                        decoration: BoxDecoration(
                          color: StudioTheme.surfaceElevated,
                          borderRadius: BorderRadius.circular(8),
                        ),
                        child: const Icon(Icons.music_note_rounded, color: StudioTheme.vocals),
                      ),
                      title: Text(item.title, maxLines: 1, overflow: TextOverflow.ellipsis),
                      subtitle: Text(
                        [item.artist, if (item.durationText != null) item.durationText!]
                            .join(' · '),
                        style: const TextStyle(color: StudioTheme.textSecondary, fontSize: 12),
                      ),
                      trailing: FilledButton.tonalIcon(
                        onPressed: () {
                          c.enqueueJob(
                            title: item.title,
                            artist: item.artist,
                            sourceKind: JobSourceKind.youTube,
                            sourceRef: 'https://www.youtube.com/watch?v=${item.videoId}',
                          );
                          c.selectTab(1);
                        },
                        icon: const Icon(Icons.add_rounded, size: 18),
                        label: const Text('Queue'),
                      ),
                    ),
                ],
              ],
            ),
          ),
        ),
      ],
    );
  }
}
