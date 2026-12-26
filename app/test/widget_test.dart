import 'package:bitstem/main.dart';
import 'package:flutter/material.dart';
import 'package:flutter_test/flutter_test.dart';

void main() {
  testWidgets('renders BitStem shell and toggles 2-Stem / 4-Stem mixer', (tester) async {
    tester.view.physicalSize = const Size(1280, 800);
    tester.view.devicePixelRatio = 1.0;
    addTearDown(tester.view.reset);

    await tester.pumpWidget(const BitStemApp());
    await tester.pumpAndSettle();

    expect(find.text('BitStem'), findsOneWidget);
    expect(find.text('Import'), findsOneWidget);
    expect(find.text('Mixer'), findsOneWidget);

    await tester.tap(find.text('Mixer'));
    await tester.pumpAndSettle();

    expect(find.text('Vocals'), findsOneWidget);
    expect(find.text('Instrumental'), findsOneWidget);

    await tester.tap(find.text('4-Stem'));
    await tester.pumpAndSettle();

    expect(find.text('Drums'), findsOneWidget);
    expect(find.text('Bass'), findsOneWidget);
    expect(find.text('Other'), findsOneWidget);
  });
}
