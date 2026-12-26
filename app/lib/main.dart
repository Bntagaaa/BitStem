import 'package:flutter/material.dart';

import 'screens/shell_screen.dart';
import 'services/app_controller.dart';
import 'theme/studio_theme.dart';

void main() {
  WidgetsFlutterBinding.ensureInitialized();
  runApp(const BitStemApp());
}

class BitStemApp extends StatefulWidget {
  const BitStemApp({super.key});

  @override
  State<BitStemApp> createState() => _BitStemAppState();
}

class _BitStemAppState extends State<BitStemApp> {
  late final AppController _controller;

  @override
  void initState() {
    super.initState();
    _controller = AppController()..initialize();
  }

  @override
  void dispose() {
    _controller.dispose();
    super.dispose();
  }

  @override
  Widget build(BuildContext context) {
    return MaterialApp(
      title: 'BitStem',
      debugShowCheckedModeBanner: false,
      theme: StudioTheme.dark(),
      home: ShellScreen(controller: _controller),
    );
  }
}
