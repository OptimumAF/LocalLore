cmake_minimum_required(VERSION 3.22)
project(locallore_workshop_publisher LANGUAGES CXX)

if(NOT WIN32 OR NOT CMAKE_SIZEOF_VOID_P EQUAL 8 OR NOT IS_DIRECTORY "${STEAMWORKS_SDK_DIR}")
  message(FATAL_ERROR "Use Windows x64 and supply the private Steamworks SDK 1.65 root in STEAMWORKS_SDK_DIR")
endif()

set(STEAM_LIBRARY "${STEAMWORKS_SDK_DIR}/redistributable_bin/win64/steam_api64.lib")
set(STEAM_DLL "${STEAMWORKS_SDK_DIR}/redistributable_bin/win64/steam_api64.dll")
file(SHA256 "${STEAM_LIBRARY}" STEAM_LIBRARY_HASH)
file(SHA256 "${STEAM_DLL}" STEAM_DLL_HASH)
if(NOT STEAM_LIBRARY_HASH STREQUAL "7b68c738457211a088bdcf583ca08a294b48345dbb59a8aa3c8c63f3646c894c"
   OR NOT STEAM_DLL_HASH STREQUAL "e6d9bafb9a41e42fba7b21553db49f8719027af3f0deb23ff86cfc44d60e776d")
  message(FATAL_ERROR "Unreviewed Steamworks SDK 1.65 import library or runtime")
endif()

add_executable(locallore-workshop-publisher main.cpp)
target_compile_features(locallore-workshop-publisher PRIVATE cxx_std_17)
target_compile_definitions(locallore-workshop-publisher PRIVATE WIN32_LEAN_AND_MEAN NOMINMAX)
target_include_directories(locallore-workshop-publisher SYSTEM PRIVATE "${STEAMWORKS_SDK_DIR}/public")
target_link_libraries(locallore-workshop-publisher PRIVATE "${STEAM_LIBRARY}" bcrypt)
add_custom_command(TARGET locallore-workshop-publisher POST_BUILD
  COMMAND "${CMAKE_COMMAND}" -E copy_if_different
          "${STEAM_DLL}" "$<TARGET_FILE_DIR:locallore-workshop-publisher>")
