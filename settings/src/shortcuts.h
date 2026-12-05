// settings/src/shortcuts.h — čista logika prečica (bez UI-ja): kanonski oblik, provera, snimanje tastera.
// Pravila MORAJU da prate crates/wm-config (canonical_combo) i crates/wm-core/src/keys.rs
// (string_to_keysym, KeyAction::parse); testovi na obe strane čuvaju iste primere.
#pragma once

#include <QList>
#include <QPair>
#include <QString>
#include <QVariantMap>

namespace shortcuts {

/// "Win+B" → "super+b"; modifikatori u redosledu super, ctrl, alt, shift; aliasi svedeni na jedan.
QString canonicalCombo(const QString& combo);

/// Da li WM zna taj taster (slova, cifre, F1–F12, strelice, XF86 itd.)
bool knownKey(const QString& key);

/// Prazan string ako je kombinacija+akcija ispravna, inače poruka greške (srpski).
/// Kombinacija bez modifikatora dozvoljena je samo za F-tastere, Print i multimedijalne tastere.
QString validate(const QString& combo, const QString& action);

/// Qt::Key + modifikatori → kanonska kombinacija; prazno ako je pritisnut samo modifikator ili nepoznat taster.
QString comboFromKey(int qtKey, int qtModifiers);

/// Čitljiv opis akcije: "exec:firefox" → "Pokreni: firefox".
QString actionLabel(const QString& action);
// Stara vrednost iz config.toml (exec:alacritty na Super+Enter…) → app:terminal…; ostalo nepromenjeno.
QString legacyDefaultApp(const QString& canonical, const QString& action);

/// {kind, arg}: "exec:firefox" → {exec, firefox}; "workspace:3" → {workspace, 3}; "close" → {close, ""}.
QVariantMap actionParts(const QString& action);

/// Lepši prikaz za korisnika: "super+shift+b" → "Super + Shift + B".
QString displayCombo(const QString& combo);

/// Podrazumevane prečice (isto što WmConfig::default_keybinds u Rustu).
/// Prečice za novije funkcije; važe i uz stariji config.toml (isto kao WmConfig::feature_defaults u Rust-u).
QList<QPair<QString, QString>> featureDefaults();

QList<QPair<QString, QString>> defaultBindings();

}  // namespace shortcuts
