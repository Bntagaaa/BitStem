import 'package:flutter/material.dart';

import '../theme/studio_theme.dart';

class WaveformView extends StatelessWidget {
  const WaveformView({
    super.key,
    required this.peaks,
    required this.playhead,
    required this.onSeek,
    this.accentColor = StudioTheme.instrumental,
  });

  final List<double> peaks;
  final double playhead;
  final ValueChanged<double> onSeek;
  final Color accentColor;

  void _handleTouch(Offset localPosition, double width) {
    if (width <= 0) return;
    onSeek((localPosition.dx / width).clamp(0.0, 1.0));
  }

  @override
  Widget build(BuildContext context) {
    return LayoutBuilder(
      builder: (context, constraints) {
        final width = constraints.maxWidth;
        return GestureDetector(
          behavior: HitTestBehavior.opaque,
          onTapDown: (d) => _handleTouch(d.localPosition, width),
          onHorizontalDragUpdate: (d) => _handleTouch(d.localPosition, width),
          child: Container(
            height: 92,
            padding: const EdgeInsets.symmetric(horizontal: 10, vertical: 12),
            decoration: BoxDecoration(
              color: StudioTheme.surfaceElevated,
              borderRadius: BorderRadius.circular(14),
              border: Border.all(color: StudioTheme.border),
            ),
            child: CustomPaint(
              size: Size(width, 68),
              painter: _WaveformPainter(
                peaks: peaks,
                playhead: playhead,
                accentColor: accentColor,
              ),
            ),
          ),
        );
      },
    );
  }
}

class _WaveformPainter extends CustomPainter {
  _WaveformPainter({
    required this.peaks,
    required this.playhead,
    required this.accentColor,
  });

  final List<double> peaks;
  final double playhead;
  final Color accentColor;

  @override
  void paint(Canvas canvas, Size size) {
    if (peaks.isEmpty) return;
    final barSpacing = size.width / peaks.length;
    final barWidth = (barSpacing * 0.58).clamp(1.5, 4.5);
    final midY = size.height / 2;

    final playedPaint = Paint()
      ..color = accentColor
      ..style = PaintingStyle.fill;
    final remainingPaint = Paint()
      ..color = StudioTheme.textSecondary.withValues(alpha: 0.35)
      ..style = PaintingStyle.fill;

    for (var i = 0; i < peaks.length; i++) {
      final frac = i / peaks.length;
      final amp = peaks[i].clamp(0.06, 1.0);
      final h = amp * size.height * 0.92;
      final x = i * barSpacing + (barSpacing - barWidth) / 2;
      final rect = RRect.fromRectAndRadius(
        Rect.fromCenter(center: Offset(x + barWidth / 2, midY), width: barWidth, height: h),
        const Radius.circular(2),
      );
      canvas.drawRRect(rect, frac <= playhead ? playedPaint : remainingPaint);
    }

    final headX = (playhead * size.width).clamp(0.0, size.width);
    final headPaint = Paint()
      ..color = Colors.white
      ..strokeWidth = 2;
    canvas.drawLine(Offset(headX, 0), Offset(headX, size.height), headPaint);
  }

  @override
  bool shouldRepaint(covariant _WaveformPainter oldDelegate) {
    return oldDelegate.playhead != playhead ||
        oldDelegate.peaks != peaks ||
        oldDelegate.accentColor != accentColor;
  }
}
