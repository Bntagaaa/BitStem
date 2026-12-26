import 'package:flutter/material.dart';

/// Modern Dark Studio / BitChord-inspired visual tokens & stem colors.
class StudioTheme {
  static const Color background = Color(0xFF0B0D12);
  static const Color surface = Color(0xFF131722);
  static const Color surfaceElevated = Color(0xFF191F2E);
  static const Color border = Color(0xFF1E2433);
  static const Color textPrimary = Color(0xFFF3F4F6);
  static const Color textSecondary = Color(0xFF9CA3AF);

  // Per-stem accent colors
  static const Color vocals = Color(0xFFF472B6);
  static const Color instrumental = Color(0xFF818CF8);
  static const Color drums = Color(0xFFFBBF24);
  static const Color bass = Color(0xFF22D3EE);
  static const Color other = Color(0xFF34D399);

  static const Color success = Color(0xFF10B981);
  static const Color danger = Color(0xFFEF4444);

  static ThemeData dark() {
    const scheme = ColorScheme.dark(
      surface: surface,
      primary: instrumental,
      secondary: vocals,
      error: danger,
    );

    return ThemeData(
      useMaterial3: true,
      brightness: Brightness.dark,
      colorScheme: scheme,
      scaffoldBackgroundColor: background,
      cardTheme: CardThemeData(
        color: surface,
        elevation: 0,
        shape: RoundedRectangleBorder(
          borderRadius: BorderRadius.circular(14),
          side: const BorderSide(color: border),
        ),
      ),
      appBarTheme: const AppBarTheme(
        backgroundColor: background,
        elevation: 0,
        scrolledUnderElevation: 0,
      ),
      inputDecorationTheme: InputDecorationTheme(
        filled: true,
        fillColor: surfaceElevated,
        hintStyle: const TextStyle(color: textSecondary),
        border: OutlineInputBorder(
          borderRadius: BorderRadius.circular(12),
          borderSide: const BorderSide(color: border),
        ),
        enabledBorder: OutlineInputBorder(
          borderRadius: BorderRadius.circular(12),
          borderSide: const BorderSide(color: border),
        ),
        focusedBorder: OutlineInputBorder(
          borderRadius: BorderRadius.circular(12),
          borderSide: const BorderSide(color: instrumental, width: 1.5),
        ),
      ),
      dividerColor: border,
      snackBarTheme: SnackBarThemeData(
        backgroundColor: surfaceElevated,
        contentTextStyle: const TextStyle(color: textPrimary),
        shape: RoundedRectangleBorder(
          borderRadius: BorderRadius.circular(10),
          side: const BorderSide(color: border),
        ),
        behavior: SnackBarBehavior.floating,
      ),
    );
  }
}
