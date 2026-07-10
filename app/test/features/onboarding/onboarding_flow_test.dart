import 'package:flutter_riverpod/flutter_riverpod.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:pirate_wallet/features/onboarding/onboarding_flow.dart';

void main() {
  group('PirateNetworkBirthdayHeight', () {
    test('uses the configured fallback for each network', () {
      expect(PirateNetwork.mainnet.defaultBirthdayHeight, 3_750_000);
      expect(PirateNetwork.testnet.defaultBirthdayHeight, 61);
      expect(PirateNetwork.regtest.defaultBirthdayHeight, 1);
    });
  });

  group('OnboardingController.reset', () {
    late ProviderContainer container;

    setUp(() {
      container = ProviderContainer();
    });

    tearDown(() {
      container.dispose();
    });

    test('preserves selected network and custom endpoint across reset', () {
      final controller = container.read(onboardingControllerProvider.notifier);

      // Simulate developer-mode selection on the create-or-import screen.
      controller
        ..setNetwork(PirateNetwork.regtest)
        ..setCustomEndpoint('127.0.0.1:9067');

      // Tapping "Create"/"Import" resets onboarding before advancing.
      controller.reset(startAt: OnboardingStep.createOrImport);

      final state = container.read(onboardingControllerProvider);
      expect(state.network, PirateNetwork.regtest);
      expect(state.customEndpoint, '127.0.0.1:9067');
      // Other fields are still cleared by reset.
      expect(state.mode, isNull);
      expect(state.mnemonic, isNull);
      expect(state.currentStep, OnboardingStep.createOrImport);
    });

    test('preserves custom activation heights across reset', () {
      final controller = container.read(onboardingControllerProvider.notifier);

      // The create/import handlers set the heights, then reset() runs right
      // before advancing. Regression guard: the overrides must survive reset,
      // otherwise completeOnboarding passes null and the feature is a no-op.
      controller
        ..setNetwork(PirateNetwork.regtest)
        ..setActivationHeights(overwinter: 1, sapling: 2, orchard: 3);

      controller.reset(startAt: OnboardingStep.createOrImport);

      final state = container.read(onboardingControllerProvider);
      expect(state.overwinterHeight, 1);
      expect(state.saplingHeight, 2);
      expect(state.orchardHeight, 3);
    });

    test('defaults to mainnet with no endpoint when nothing selected', () {
      final controller = container.read(onboardingControllerProvider.notifier);

      controller.reset();

      final state = container.read(onboardingControllerProvider);
      expect(state.network, PirateNetwork.mainnet);
      expect(state.customEndpoint, isNull);
    });

    test('clears network-specific settings when switching networks', () {
      final controller = container.read(onboardingControllerProvider.notifier);

      controller
        ..setNetwork(PirateNetwork.regtest)
        ..setBirthdayHeight(42)
        ..setCustomEndpoint('127.0.0.1:9067')
        ..setActivationHeights(overwinter: 1, sapling: 2, orchard: 3)
        ..setNetwork(PirateNetwork.mainnet);

      final state = container.read(onboardingControllerProvider);
      expect(state.network, PirateNetwork.mainnet);
      expect(state.birthdayHeight, isNull);
      expect(state.customEndpoint, isNull);
      expect(state.overwinterHeight, isNull);
      expect(state.saplingHeight, isNull);
      expect(state.orchardHeight, isNull);
    });

    test('allows clearing custom network settings', () {
      final controller = container.read(onboardingControllerProvider.notifier);

      controller
        ..setCustomEndpoint('127.0.0.1:9067')
        ..setActivationHeights(overwinter: 1, sapling: 2, orchard: 3)
        ..setCustomEndpoint(null)
        ..setActivationHeights();

      final state = container.read(onboardingControllerProvider);
      expect(state.customEndpoint, isNull);
      expect(state.overwinterHeight, isNull);
      expect(state.saplingHeight, isNull);
      expect(state.orchardHeight, isNull);
    });
  });
}
