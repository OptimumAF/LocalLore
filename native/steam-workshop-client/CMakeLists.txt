cmake_minimum_required(VERSION 3.22)
project(locallore_steam_workshop_client LANGUAGES CXX)

if(NOT WIN32 OR NOT MSVC OR NOT CMAKE_GENERATOR_PLATFORM STREQUAL "x64")
  message(FATAL_ERROR "Use the Visual Studio generator with -A x64")
endif()
if(NOT IS_ABSOLUTE "${STEAMWORKS_SDK_DIR}" OR NOT IS_DIRECTORY "${STEAMWORKS_SDK_DIR}")
  message(FATAL_ERROR "Set STEAMWORKS_SDK_DIR to a verified local Valve SDK 1.65 directory")
endif()

function(require_sdk_file relative expected)
  set(input "${STEAMWORKS_SDK_DIR}/${relative}")
  if(NOT EXISTS "${input}")
    message(FATAL_ERROR "Steamworks SDK file missing: ${relative}")
  endif()
  file(SHA256 "${input}" actual)
  if(NOT actual STREQUAL expected)
    message(FATAL_ERROR "Steamworks SDK identity differs: ${relative}")
  endif()
endfunction()

require_sdk_file(public/steam/steam_api.h
  2e936125192e54277657bc022688694c9e5ec40801d4e4fcdd939724b80d3670)
require_sdk_file(public/steam/isteamugc.h
  456fff706ca57263473be44693a03339bbacd9d9c467c39d3c432e4b3aac69c7)
require_sdk_file(redistributable_bin/win64/steam_api64.lib
  7b68c738457211a088bdcf583ca08a294b48345dbb59a8aa3c8c63f3646c894c)
require_sdk_file(redistributable_bin/win64/steam_api64.dll
  e6d9bafb9a41e42fba7b21553db49f8719027af3f0deb23ff86cfc44d60e776d)

add_executable(locallore-steam-workshop-client main.cpp)
target_compile_features(locallore-steam-workshop-client PRIVATE cxx_std_20)
target_include_directories(locallore-steam-workshop-client SYSTEM PRIVATE "${STEAMWORKS_SDK_DIR}/public")
target_link_directories(locallore-steam-workshop-client PRIVATE
  "${STEAMWORKS_SDK_DIR}/redistributable_bin/win64")
target_link_libraries(locallore-steam-workshop-client PRIVATE steam_api64)
target_compile_options(locallore-steam-workshop-client PRIVATE /W4 /WX /Brepro)
target_link_options(locallore-steam-workshop-client PRIVATE /Brepro /INCREMENTAL:NO)
add_custom_command(TARGET locallore-steam-workshop-client POST_BUILD
  COMMAND "${CMAKE_COMMAND}" -E copy_if_different
    "${STEAMWORKS_SDK_DIR}/redistributable_bin/win64/steam_api64.dll"
    "$<TARGET_FILE_DIR:locallore-steam-workshop-client>/steam_api64.dll"
  VERBATIM)
