/// Onboarding flow state management
///
/// Manages the multi-step onboarding process with validation
library;

import 'dart:async';

import 'package:flutter/foundation.dart';
import 'package:flutter_riverpod/flutter_riverpod.dart';
import '../../core/providers/wallet_providers.dart';
import '../../core/ffi/ffi_bridge.dart';
import '../../core/ffi/generated/models.dart';
import '../../core/services/birthday_update_service.dart';

/// Pirate network types
enum PirateNetwork { mainnet, testnet, regtest }

extension PirateNetworkBirthdayHeight on PirateNetwork {
  int get defaultBirthdayHeight {
    switch (this) {
      case PirateNetwork.mainnet:
        return 3_750_000;
      case PirateNetwork.testnet:
        return 61;
      case PirateNetwork.regtest:
        return 1;
    }
  }
}

/// Onboarding steps
enum OnboardingStep {
  welcome,
  createOrImport,
  setupPassphrase,
  biometrics,
  backupWarning,
  seedDisplay,
  seedConfirm,
  birthdayPicker,
  complete,
}

/// Onboarding mode
enum OnboardingMode {
  create,
  import,
  watchOnly, // viewing key import
}

/// Onboarding state
class OnboardingState {
  final OnboardingStep currentStep;
  final OnboardingMode? mode;
  final String? mnemonic;
  final MnemonicLanguage? mnemonicLanguage;
  final String? passphrase;
  final bool biometricsEnabled;
  final int? birthdayHeight;
  final bool seedBackedUp;
  final PirateNetwork network;
  final String? customEndpoint;
  final int? overwinterHeight;
  final int? saplingHeight;
  final int? orchardHeight;

  const OnboardingState({
    this.currentStep = OnboardingStep.welcome,
    this.mode,
    this.mnemonic,
    this.mnemonicLanguage,
    this.passphrase,
    this.biometricsEnabled = false,
    this.birthdayHeight,
    this.seedBackedUp = false,
    this.network = PirateNetwork.mainnet,
    this.customEndpoint,
    this.overwinterHeight,
    this.saplingHeight,
    this.orchardHeight,
  });

  OnboardingState copyWith({
    OnboardingStep? currentStep,
    OnboardingMode? mode,
    String? mnemonic,
    MnemonicLanguage? mnemonicLanguage,
    String? passphrase,
    bool? biometricsEnabled,
    int? birthdayHeight,
    bool clearBirthdayHeight = false,
    bool? seedBackedUp,
    PirateNetwork? network,
    String? customEndpoint,
    bool clearCustomEndpoint = false,
    int? overwinterHeight,
    bool clearOverwinterHeight = false,
    int? saplingHeight,
    bool clearSaplingHeight = false,
    int? orchardHeight,
    bool clearOrchardHeight = false,
  }) {
    return OnboardingState(
      currentStep: currentStep ?? this.currentStep,
      mode: mode ?? this.mode,
      mnemonic: mnemonic ?? this.mnemonic,
      mnemonicLanguage: mnemonicLanguage ?? this.mnemonicLanguage,
      passphrase: passphrase ?? this.passphrase,
      biometricsEnabled: biometricsEnabled ?? this.biometricsEnabled,
      birthdayHeight: clearBirthdayHeight
          ? null
          : birthdayHeight ?? this.birthdayHeight,
      seedBackedUp: seedBackedUp ?? this.seedBackedUp,
      network: network ?? this.network,
      customEndpoint: clearCustomEndpoint
          ? null
          : customEndpoint ?? this.customEndpoint,
      overwinterHeight: clearOverwinterHeight
          ? null
          : overwinterHeight ?? this.overwinterHeight,
      saplingHeight: clearSaplingHeight
          ? null
          : saplingHeight ?? this.saplingHeight,
      orchardHeight: clearOrchardHeight
          ? null
          : orchardHeight ?? this.orchardHeight,
    );
  }

  /// Check if can proceed to next step
  bool canProceed() {
    switch (currentStep) {
      case OnboardingStep.welcome:
        return true;
      case OnboardingStep.createOrImport:
        return mode != null;
      case OnboardingStep.setupPassphrase:
        return passphrase != null && passphrase!.isNotEmpty;
      case OnboardingStep.biometrics:
        return true; // Biometrics is optional
      case OnboardingStep.backupWarning:
        return true;
      case OnboardingStep.seedDisplay:
        return true;
      case OnboardingStep.seedConfirm:
        return seedBackedUp;
      case OnboardingStep.birthdayPicker:
        return birthdayHeight != null;
      case OnboardingStep.complete:
        return false; // Final step
    }
  }

  /// Get next step based on current state
  OnboardingStep? getNextStep() {
    switch (currentStep) {
      case OnboardingStep.welcome:
        return OnboardingStep.createOrImport;
      case OnboardingStep.createOrImport:
        return OnboardingStep.setupPassphrase;
      case OnboardingStep.setupPassphrase:
        return OnboardingStep.biometrics;
      case OnboardingStep.biometrics:
        if (mode == OnboardingMode.create) {
          return OnboardingStep.backupWarning;
        } else {
          return OnboardingStep.birthdayPicker;
        }
      case OnboardingStep.backupWarning:
        return OnboardingStep.seedDisplay;
      case OnboardingStep.seedDisplay:
        return OnboardingStep.seedConfirm;
      case OnboardingStep.seedConfirm:
        // For new wallets, skip birthday picker and auto-use latest block height
        // For import/restore, show birthday picker
        if (mode == OnboardingMode.create) {
          return OnboardingStep.complete;
        } else {
          return OnboardingStep.birthdayPicker;
        }
      case OnboardingStep.birthdayPicker:
        return OnboardingStep.complete;
      case OnboardingStep.complete:
        return null;
    }
  }
}

/// Onboarding flow controller
class OnboardingController extends Notifier<OnboardingState> {
  @override
  OnboardingState build() {
    return const OnboardingState();
  }

  void setMode(OnboardingMode mode) {
    state = state.copyWith(mode: mode);
  }

  void setMnemonic(String mnemonic, {MnemonicLanguage? mnemonicLanguage}) {
    state = state.copyWith(
      mnemonic: mnemonic,
      mnemonicLanguage: mnemonicLanguage ?? state.mnemonicLanguage,
    );
  }

  void setPassphrase(String passphrase) {
    state = state.copyWith(passphrase: passphrase);
  }

  void setBiometrics({required bool enabled}) {
    state = state.copyWith(biometricsEnabled: enabled);
  }

  void setBirthdayHeight(int height) {
    state = state.copyWith(birthdayHeight: height);
  }

  void setNetwork(PirateNetwork network) {
    if (network == state.network) {
      return;
    }
    state = state.copyWith(
      network: network,
      clearBirthdayHeight: true,
      clearCustomEndpoint: true,
      clearOverwinterHeight: true,
      clearSaplingHeight: true,
      clearOrchardHeight: true,
    );
  }

  void setCustomEndpoint(String? endpoint) {
    state = state.copyWith(
      customEndpoint: endpoint,
      clearCustomEndpoint: endpoint == null,
    );
  }

  void setActivationHeights({int? overwinter, int? sapling, int? orchard}) {
    state = state.copyWith(
      overwinterHeight: overwinter,
      clearOverwinterHeight: overwinter == null,
      saplingHeight: sapling,
      clearSaplingHeight: sapling == null,
      orchardHeight: orchard,
      clearOrchardHeight: orchard == null,
    );
  }

  void markSeedBackedUp() {
    state = state.copyWith(seedBackedUp: true);
  }

  void nextStep() {
    final next = state.getNextStep();
    if (next != null) {
      state = state.copyWith(currentStep: next);
    }
  }

  void previousStep() {
    // Navigate backwards (simplified for now)
    const steps = OnboardingStep.values;
    final currentIndex = steps.indexOf(state.currentStep);
    if (currentIndex > 0) {
      state = state.copyWith(currentStep: steps[currentIndex - 1]);
    }
  }

  void reset({OnboardingStep startAt = OnboardingStep.createOrImport}) {
    // Preserve the developer-mode network selection, custom endpoint, and
    // activation-height overrides across resets. The create/import flows reset
    // onboarding state right before they advance, and without carrying these
    // over the user's chosen network (e.g. regtest/testnet), lightwalletd
    // endpoint, and custom Overwinter/Sapling/Orchard heights would be silently
    // discarded, causing the wallet to always be created on mainnet with the
    // built-in activation heights.
    state = OnboardingState(
      currentStep: startAt,
      network: state.network,
      customEndpoint: state.customEndpoint,
      overwinterHeight: state.overwinterHeight,
      saplingHeight: state.saplingHeight,
      orchardHeight: state.orchardHeight,
    );
  }

  /// Complete onboarding and create/import wallet
  Future<void> complete(String walletName) async {
    final mode = state.mode;
    if (mode == null) {
      throw StateError('Onboarding mode not selected');
    }

    String finalWalletName = walletName;
    if (state.network == PirateNetwork.regtest) {
      finalWalletName = '$walletName [REGTEST]';
    } else if (state.network == PirateNetwork.testnet) {
      finalWalletName = '$walletName [TESTNET]';
    }

    switch (mode) {
      case OnboardingMode.create:
        // For new wallets, wait for a lightwalletd tip and set birthday to tip-10
        int? birthday = state.birthdayHeight;
        _BirthdayResolution? resolution;
        if (birthday == null) {
          resolution = await _resolveBirthdayHeight();
          birthday = resolution.height;
          state = state.copyWith(birthdayHeight: birthday);
        }

        // If we have a mnemonic in state (from seed display), use restore_wallet
        // to create wallet with that specific mnemonic. Otherwise, use create_wallet
        // which generates a new mnemonic.
        final WalletId walletId;
        if (state.mnemonic != null && state.mnemonic!.isNotEmpty) {
          walletId = await ref.read(restoreWalletProvider)(
            name: finalWalletName,
            mnemonic: state.mnemonic!,
            birthday: birthday,
            mnemonicLanguage: state.mnemonicLanguage,
            networkType: state.network.name,
            endpoint: state.customEndpoint,
            overwinterHeight: state.overwinterHeight,
            saplingHeight: state.saplingHeight,
            orchardHeight: state.orchardHeight,
          );
        } else {
          walletId = await ref.read(createWalletProvider)(
            name: finalWalletName,
            birthday: birthday,
            mnemonicLanguage: state.mnemonicLanguage,
            networkType: state.network.name,
            endpoint: state.customEndpoint,
            overwinterHeight: state.overwinterHeight,
            saplingHeight: state.saplingHeight,
            orchardHeight: state.orchardHeight,
          );
        }
        if (resolution?.timedOut ?? false) {
          await BirthdayUpdateService.markPending(walletId, birthday);
          unawaited(
            BirthdayUpdateService.updateWhenAvailable(
              walletId,
              birthday,
              onWalletsUpdated: ref.read(refreshWalletsProvider),
            ),
          );
        }
        break;
      case OnboardingMode.import:
        final mnemonic = state.mnemonic;
        if (mnemonic == null || mnemonic.isEmpty) {
          throw StateError('Mnemonic not provided for restore');
        }
        await ref.read(restoreWalletProvider)(
          name: finalWalletName,
          mnemonic: mnemonic,
          birthday: state.birthdayHeight,
          mnemonicLanguage: state.mnemonicLanguage,
          networkType: state.network.name,
          endpoint: state.customEndpoint,
          overwinterHeight: state.overwinterHeight,
          saplingHeight: state.saplingHeight,
          orchardHeight: state.orchardHeight,
        );
        break;
      case OnboardingMode.watchOnly:
        throw StateError(
          'Watch-only onboarding must use viewing key import flow',
        );
    }

    // After wallet creation, unlock the app with the passphrase
    // The passphrase was set during onboarding, so we just need to mark as unlocked
    if (state.passphrase != null && state.passphrase!.isNotEmpty) {
      try {
        await FfiBridge.unlockApp(state.passphrase!);
        ref.read(appUnlockedProvider.notifier).unlocked = true;
      } catch (e) {
        // If unlock fails, it's okay - user will need to unlock on next launch
        debugPrint('Failed to unlock app after wallet creation: $e');
      }
    }

    state = state.copyWith(currentStep: OnboardingStep.complete);
  }

  Future<_BirthdayResolution> _resolveBirthdayHeight() async {
    const maxWait = Duration(seconds: 25);
    const fetchTimeout = Duration(seconds: 8);
    final fallbackHeight = _resolveBirthdayFallbackHeight();
    var attempt = 0;
    final start = DateTime.now();

    final networkType = state.network.name;
    final endpoint = state.customEndpoint;

    // Regtest chains start from genesis and are typically local nodes that are
    // unreachable through privacy transports. Skip the (potentially slow) tip
    // probe and use the genesis-based fallback height immediately so wallet
    // creation does not block on an unreachable endpoint.
    if (state.network == PirateNetwork.regtest) {
      return _BirthdayResolution(height: fallbackHeight, timedOut: false);
    }

    while (DateTime.now().difference(start) < maxWait) {
      int? height;
      try {
        height = await BirthdayUpdateService.fetchLatestBirthdayHeight(
          networkType: networkType,
          endpoint: endpoint,
        ).timeout(fetchTimeout);
      } catch (_) {
        height = null;
      }
      if (height != null) {
        return _BirthdayResolution(height: height, timedOut: false);
      }
      attempt += 1;
      final elapsed = DateTime.now().difference(start);
      if (elapsed >= maxWait) {
        break;
      }
      final delaySeconds = attempt < 3 ? 2 : (attempt < 6 ? 4 : 6);
      await Future<void>.delayed(Duration(seconds: delaySeconds));
    }

    return _BirthdayResolution(height: fallbackHeight, timedOut: true);
  }

  int _resolveBirthdayFallbackHeight() {
    return state.network.defaultBirthdayHeight;
  }
}

class _BirthdayResolution {
  final int height;
  final bool timedOut;

  const _BirthdayResolution({required this.height, required this.timedOut});
}

/// Provider for onboarding controller
final onboardingControllerProvider =
    NotifierProvider<OnboardingController, OnboardingState>(
      OnboardingController.new,
    );
