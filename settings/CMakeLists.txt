cmake_minimum_required(VERSION 3.21)
include(${CMAKE_CURRENT_SOURCE_DIR}/../cmake/wavewm_version.cmake)
project(wavewm-settings VERSION ${WAVEWM_VERSION} LANGUAGES CXX)
add_compile_definitions(WAVEWM_VERSION="${WAVEWM_VERSION_FULL}")

set(CMAKE_CXX_STANDARD 17)
set(CMAKE_CXX_STANDARD_REQUIRED ON)
set(CMAKE_AUTOMOC ON)

find_package(Qt6 REQUIRED COMPONENTS Core Gui Qml Quick QuickControls2 Network Test)

qt_add_resources(UI_RESOURCES ui.qrc)
include(${CMAKE_CURRENT_SOURCE_DIR}/../cmake/wavewm_i18n.cmake)

add_library(settings_core STATIC src/backend.cpp src/minitoml.cpp src/desktopentry.cpp src/shortcuts.cpp src/defaultapps.cpp src/wallpapers.cpp)
target_link_libraries(settings_core PUBLIC Qt6::Core Qt6::Gui)
target_include_directories(settings_core PUBLIC src)

add_executable(wavewm-settings src/main.cpp ../desktop/src/iconprovider.cpp ${UI_RESOURCES} $<TARGET_OBJECTS:wavewm_i18n>)
target_include_directories(wavewm-settings PRIVATE ../desktop/src)
target_link_libraries(wavewm-settings PRIVATE settings_core Qt6::Qml Qt6::Quick Qt6::QuickControls2 Qt6::Network)

enable_testing()
add_executable(settings_tests tests/test_backend.cpp $<TARGET_OBJECTS:wavewm_i18n>)
target_link_libraries(settings_tests PRIVATE settings_core Qt6::Test Qt6::Gui)
add_test(NAME settings_tests COMMAND settings_tests)

install(TARGETS wavewm-settings RUNTIME DESTINATION bin)
install(FILES data/wavewm-settings.desktop DESTINATION share/applications)
