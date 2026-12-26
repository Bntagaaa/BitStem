import 'package:flutter/material.dart';

import '../services/app_controller.dart';
import '../theme/studio_theme.dart';
import '../widgets/model_banner.dart';
import 'import_screen.dart';
import 'mixer_screen.dart';
import 'queue_screen.dart';

class ShellScreen extends StatelessWidget {
  const ShellScreen({super.key, required this.controller});

  final AppController controller;

  @override
  Widget build(BuildContext context) {
    return ListenableBuilder(
      listenable: controller,
      builder: (context, _) {
        final wide = MediaQuery.sizeOf(context).width >= 800;
        final pages = [
          ImportScreen(controller: controller),
          QueueScreen(controller: controller),
          MixerScreen(controller: controller),
        ];

        final content = Column(
          children: [
            Padding(
              padding: const EdgeInsets.fromLTRB(16, 12, 16, 4),
              child: ModelBanner(
                status: controller.modelStatus,
                onDownload: controller.downloadModel,
              ),
            ),
            Expanded(
              child: IndexedStack(
                index: controller.selectedTab,
                children: pages,
              ),
            ),
          ],
        );

        if (wide) {
          return Scaffold(
            body: Row(
              children: [
                Container(
                  width: 210,
                  decoration: const BoxDecoration(
                    color: StudioTheme.surface,
                    border: Border(right: BorderSide(color: StudioTheme.border)),
                  ),
                  child: Column(
                    crossAxisAlignment: CrossAxisAlignment.start,
                    children: [
                      const Padding(
                        padding: EdgeInsets.fromLTRB(20, 22, 20, 18),
                        child: Row(
                          children: [
                            Icon(Icons.graphic_eq_rounded, color: StudioTheme.vocals, size: 24),
                            SizedBox(width: 10),
                            Text(
                              'BitStem',
                              style: TextStyle(fontSize: 19, fontWeight: FontWeight.w800),
                            ),
                          ],
                        ),
                      ),
                      _SidebarItem(
                        icon: Icons.add_circle_outline_rounded,
                        label: 'Import',
                        selected: controller.selectedTab == 0,
                        onTap: () => controller.selectTab(0),
                      ),
                      _SidebarItem(
                        icon: Icons.queue_music_rounded,
                        label: 'Queue (${controller.jobs.length})',
                        selected: controller.selectedTab == 1,
                        onTap: () => controller.selectTab(1),
                      ),
                      _SidebarItem(
                        icon: Icons.tune_rounded,
                        label: 'Mixer',
                        selected: controller.selectedTab == 2,
                        onTap: () => controller.selectTab(2),
                      ),
                      const Spacer(),
                      Padding(
                        padding: const EdgeInsets.all(16),
                        child: Text(
                          'Core v${controller.coreVersion}',
                          style: const TextStyle(
                            fontSize: 11,
                            color: StudioTheme.textSecondary,
                          ),
                        ),
                      ),
                    ],
                  ),
                ),
                Expanded(child: content),
              ],
            ),
          );
        }

        return Scaffold(
          appBar: AppBar(
            title: const Row(
              children: [
                Icon(Icons.graphic_eq_rounded, color: StudioTheme.vocals, size: 22),
                SizedBox(width: 8),
                Text('BitStem', style: TextStyle(fontWeight: FontWeight.w800)),
              ],
            ),
          ),
          body: content,
          bottomNavigationBar: NavigationBar(
            backgroundColor: StudioTheme.surface,
            selectedIndex: controller.selectedTab,
            onDestinationSelected: controller.selectTab,
            destinations: [
              const NavigationDestination(
                icon: Icon(Icons.add_circle_outline_rounded),
                label: 'Import',
              ),
              NavigationDestination(
                icon: Badge(
                  isLabelVisible: controller.jobs.isNotEmpty,
                  label: Text('${controller.jobs.length}'),
                  child: const Icon(Icons.queue_music_rounded),
                ),
                label: 'Queue',
              ),
              const NavigationDestination(
                icon: Icon(Icons.tune_rounded),
                label: 'Mixer',
              ),
            ],
          ),
        );
      },
    );
  }
}

class _SidebarItem extends StatelessWidget {
  const _SidebarItem({
    required this.icon,
    required this.label,
    required this.selected,
    required this.onTap,
  });

  final IconData icon;
  final String label;
  final bool selected;
  final VoidCallback onTap;

  @override
  Widget build(BuildContext context) {
    return Padding(
      padding: const EdgeInsets.symmetric(horizontal: 10, vertical: 3),
      child: Material(
        type: MaterialType.transparency,
        child: ListTile(
          dense: true,
          shape: RoundedRectangleBorder(borderRadius: BorderRadius.circular(10)),
          selected: selected,
          selectedTileColor: StudioTheme.instrumental.withValues(alpha: 0.14),
          leading: Icon(
            icon,
            color: selected ? StudioTheme.instrumental : StudioTheme.textSecondary,
            size: 20,
          ),
          title: Text(
            label,
            style: TextStyle(
              fontWeight: selected ? FontWeight.w600 : FontWeight.w500,
              color: selected ? StudioTheme.textPrimary : StudioTheme.textSecondary,
            ),
          ),
          onTap: onTap,
        ),
      ),
    );
  }
}
