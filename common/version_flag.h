// Zajednička obrada `--version` / `-V` za Qt programe. Poziva se prvo u main(), pre QGuiApplication,
// pa radi i bez X servera. WAVEWM_VERSION dolazi iz CMake-a (čita se iz korenskog Cargo.toml).
#pragma once
#include <cstdio>
#include <cstring>

#ifndef WAVEWM_VERSION
#define WAVEWM_VERSION "?"
#endif

// Vraća true ako je ispisana verzija (ili pomoć, kad je `help` zadat) i program treba odmah da izađe.
// Radi bez X servera (pre QGuiApplication).
inline bool wavewmHandleVersionFlag(int argc, char* argv[], const char* name, const char* help = nullptr) {
    for (int i = 1; i < argc; ++i) {
        if (std::strcmp(argv[i], "--version") == 0 || std::strcmp(argv[i], "-V") == 0) {
            std::printf("%s %s\n", name, WAVEWM_VERSION);
            return true;
        }
        if (help && (std::strcmp(argv[i], "--help") == 0 || std::strcmp(argv[i], "-h") == 0)) {
            std::printf("%s %s — %s\n\n  -V, --version   print the version\n  -h, --help      this help\n", name, WAVEWM_VERSION, help);
            return true;
        }
    }
    return false;
}
