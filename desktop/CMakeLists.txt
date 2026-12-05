cmake_minimum_required(VERSION 3.21)
include(${CMAKE_CURRENT_SOURCE_DIR}/../cmake/wavewm_version.cmake)
project(wavewm-desktop VERSION ${WAVEWM_VERSION} LANGUAGES C CXX)
add_compile_definitions(WAVEWM_VERSION="${WAVEWM_VERSION_FULL}")

set(CMAKE_CXX_STANDARD 17)
set(CMAKE_CXX_STANDARD_REQUIRED ON)
set(CMAKE_AUTOMOC ON)

find_package(Qt6 REQUIRED COMPONENTS Core Gui Qml Quick QuickControls2 Network Test)

# zajednički dijelovi s aplikacijom za postavke
set(SHARED ${CMAKE_CURRENT_SOURCE_DIR}/../settings/src)

qt_add_resources(UI_RESOURCES_SRC ui.qrc)
include(${CMAKE_CURRENT_SOURCE_DIR}/../cmake/wavewm_i18n.cmake)
# Resursi (QML + prevodi) se prevode JEDNOM, u objektnu biblioteku koju dele sva tri programa; kad bi svaki
# program imao svoj qrc_*.cpp iz istog foldera, paralelna gradnja (make -j) bi ih prepisivala jedan drugom.
add_library(desktop_ui OBJECT ${UI_RESOURCES_SRC})
target_link_libraries(desktop_ui PRIVATE Qt6::Core)
set(UI_RESOURCES $<TARGET_OBJECTS:desktop_ui> $<TARGET_OBJECTS:wavewm_i18n>)

find_package(PkgConfig REQUIRED)
pkg_check_modules(XCB REQUIRED IMPORTED_TARGET xcb)
add_library(desktop_core STATIC
    src/desktopbackend.cpp src/rootbackdrop.cpp src/widgets.cpp src/iconlayout.cpp src/iconprovider.cpp src/menuitems.cpp src/polkithelpers.cpp
    ${SHARED}/minitoml.cpp ${SHARED}/desktopentry.cpp)
target_link_libraries(desktop_core PUBLIC Qt6::Core Qt6::Gui Qt6::Qml Qt6::Quick PkgConfig::XCB)
target_include_directories(desktop_core PUBLIC src ${SHARED})

add_executable(wavewm-desktop src/main.cpp ${UI_RESOURCES})
target_link_libraries(wavewm-desktop PRIVATE desktop_core Qt6::QuickControls2 Qt6::Network)

add_executable(wavewm-menu src/menu_main.cpp ${UI_RESOURCES})
target_link_libraries(wavewm-menu PRIVATE desktop_core Qt6::QuickControls2)

# Paketi (PKGBUILD) traže polkit agenta: bez ovoga bi paket tiho ostao bez njega.
option(WAVEWM_REQUIRE_POLKIT "Prekini build ako wavewm-polkit ne može da se izgradi" OFF)
# wavewm-polkit: agent za polkit (libpolkit-agent-1 dolazi uz paket polkit; X11 za Caps Lock)
find_package(PkgConfig)
if(PkgConfig_FOUND)
    pkg_check_modules(POLKIT_AGENT IMPORTED_TARGET polkit-agent-1)
endif()
find_package(X11)
if(POLKIT_AGENT_FOUND AND X11_FOUND)
    add_executable(wavewm-polkit src/polkit_main.cpp src/polkitagent.cpp src/polkitlistener.c ${UI_RESOURCES})
    target_link_libraries(wavewm-polkit PRIVATE desktop_core Qt6::QuickControls2 PkgConfig::POLKIT_AGENT X11::X11)
    install(TARGETS wavewm-polkit RUNTIME DESTINATION bin)
elseif(WAVEWM_REQUIRE_POLKIT)
    message(FATAL_ERROR "WAVEWM_REQUIRE_POLKIT=ON, a polkit-agent-1 ili X11 nije pronađen (Arch: polkit, libx11)")
else()
    message(WARNING "polkit-agent-1 ili X11 nije pronađen: wavewm-polkit se ne gradi")
endif()

enable_testing()
add_executable(desktop_tests tests/test_desktop.cpp $<TARGET_OBJECTS:wavewm_i18n>)
target_link_libraries(desktop_tests PRIVATE desktop_core Qt6::Test)
target_compile_definitions(desktop_tests PRIVATE WAVEWM_PO_DIR="${CMAKE_CURRENT_SOURCE_DIR}/../po")
add_test(NAME desktop_tests COMMAND desktop_tests)

install(TARGETS wavewm-desktop wavewm-menu RUNTIME DESTINATION bin)
