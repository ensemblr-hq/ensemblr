# "Send to Concierge" in KDE's Share menu, the one Spectacle, Gwenview and
# Okular show. The menu comes from the Purpose framework and each item is a Qt
# plugin; this one is modelled on Purpose's own Telegram plugin and does as
# little: it starts `concierge-linux --share` with the files it is handed.
#
# It links against the host's Qt 6 and KF6, so it can't ride in the AppImage.
# nix/concierge-purpose.nix builds it; Purpose finds it through
# QT_PLUGIN_PATH under kf6/purpose/.
cmake_minimum_required(VERSION 3.16)
project(concierge-purpose LANGUAGES CXX)

find_package(ECM REQUIRED NO_MODULE)
list(APPEND CMAKE_MODULE_PATH ${ECM_MODULE_PATH})

include(KDEInstallDirs)
include(KDECMakeSettings)
include(KDECompilerSettings NO_POLICY_SCOPE)

find_package(Qt6 REQUIRED COMPONENTS Core)
find_package(KF6 REQUIRED COMPONENTS CoreAddons Purpose)

# What the plugin runs: a bare name is looked up on PATH, which an app started
# from a launcher may not have right, so nix/concierge-purpose.nix passes the
# store path of the app. Purpose's `exec:` constraint takes either.
set(CONCIERGE_LINUX "concierge-linux" CACHE STRING "The concierge-linux program: a name on PATH or an absolute path")
configure_file(conciergeplugin.json.in "${CMAKE_CURRENT_BINARY_DIR}/conciergeplugin.json" @ONLY)

# kcoreaddons_add_plugin wants one; KDECMakeSettings leaves it unset here.
set(CMAKE_LIBRARY_OUTPUT_DIRECTORY "${CMAKE_BINARY_DIR}/bin")

kcoreaddons_add_plugin(conciergeplugin
    SOURCES conciergeplugin.cpp
    INSTALL_NAMESPACE "kf6/purpose"
)
target_link_libraries(conciergeplugin Qt6::Core KF6::CoreAddons KF6::Purpose)
# The plugin's metadata is the generated file, found through the include path.
target_include_directories(conciergeplugin PRIVATE "${CMAKE_CURRENT_BINARY_DIR}")
target_compile_definitions(conciergeplugin PRIVATE CONCIERGE_LINUX="${CONCIERGE_LINUX}")
