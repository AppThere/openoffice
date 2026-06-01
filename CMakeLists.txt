cmake_minimum_required(VERSION 3.15)
project(OpenOffice LANGUAGES C CXX)

# C++20 and native STL support
set(CMAKE_CXX_STANDARD 20)
set(CMAKE_CXX_STANDARD_REQUIRED ON)
set(CMAKE_CXX_EXTENSIONS OFF)

# Configure output directories
set(CMAKE_RUNTIME_OUTPUT_DIRECTORY ${CMAKE_BINARY_DIR}/bin)
if(WIN32)
  set(CMAKE_LIBRARY_OUTPUT_DIRECTORY ${CMAKE_BINARY_DIR}/bin)
else()
  set(CMAKE_LIBRARY_OUTPUT_DIRECTORY ${CMAKE_BINARY_DIR}/lib)
endif()
set(CMAKE_ARCHIVE_OUTPUT_DIRECTORY ${CMAKE_BINARY_DIR}/lib)

# Common options
option(AOO_DEBUG "Build with debug symbols" ON)
option(AOO_PRODUCT "Build product version" OFF)

if(AOO_DEBUG)
  set(CMAKE_BUILD_TYPE "Debug" CACHE STRING "Build type" FORCE)
else()
  set(CMAKE_BUILD_TYPE "Release" CACHE STRING "Build type" FORCE)
endif()

# Determine CPU architecture macro
if(CMAKE_SIZEOF_VOID_P EQUAL 8)
  add_compile_definitions(X86_64)
else()
  add_compile_definitions(INTEL)
endif()

# Platform and compiler configurations
if(MSVC)
  # Global definitions for MSVC
  add_compile_definitions(
    WIN32
    _WIN32
    WNT
    MSC
    _MT
    _DLL
    _SNPRINTF_H
    CPPU_ENV=msci
    _CRT_SECURE_NO_DEPRECATE
    _CRT_NONSTDC_NO_DEPRECATE
    _CRT_NON_CONFORMING_SWPRINTFS
    NOMINMAX
    _SILENCE_STDEXT_HASH_DEPRECATION_WARNINGS
    _HAS_AUTO_PTR_ETC=1
  )
  
  # Global flags for MSVC
  add_compile_options(
    /EHsc # Exceptions enabled (standard C++ exceptions)
    /GR   # Enable RTTI
    /Gy   # Function-level linking
    /GS   # Buffer security check
    /wd4005 # Disable warning for macro redefinition
    /wd4251 # Disable warning for DLL interface for templates
    /wd4996 # Disable deprecation warnings
  )
  
  if(AOO_PRODUCT)
    add_compile_options(/O2 /Ob2 /Oi /Ot)
  else()
    add_compile_options(/Od /Zi)
    add_link_options(/DEBUG)
  endif()

else()
  # UNIX/Linux/macOS/Android/iOS configs
  add_compile_definitions(
    UNIX
    UNX
    _PTHREADS
    CPPU_ENV=gcc3
  )
  
  add_compile_options(
    -Wall
    -fPIC
    -fvisibility=hidden
    -fvisibility-inlines-hidden
  )
  
  if(APPLE)
    add_compile_definitions(MACOSX)
  elseif(ANDROID)
    add_compile_definitions(ANDROID)
  else()
    add_compile_definitions(LINUX)
  endif()
  
  if(AOO_PRODUCT)
    add_compile_options(-O3)
  else()
    add_compile_options(-O0 -g3)
  endif()
endif()

# Download and configure Boost headers
include(FetchContent)
FetchContent_Declare(
  boost
  URL https://archives.boost.io/release/1.55.0/source/boost_1_55_0.tar.gz
  URL_HASH MD5=93780777cfbf999a600f62883bd54b17
)
FetchContent_GetProperties(boost)
if(NOT boost_POPULATED)
  FetchContent_Populate(boost)
endif()

add_library(boost_headers INTERFACE)
target_include_directories(boost_headers INTERFACE ${boost_SOURCE_DIR})

# Global Include Directories
include_directories(
  ${CMAKE_SOURCE_DIR}/main/solver/inc
)

if(MSVC)
  add_library(msvc_abort_behavior OBJECT ${CMAKE_SOURCE_DIR}/main/ucpp/msvc_abort_behavior.c)
  
  macro(add_executable target)
    _add_executable(${target} ${ARGN})
    if(TARGET ${target})
      get_target_property(is_imported ${target} IMPORTED)
      if(NOT is_imported)
        get_target_property(alias_target ${target} ALIAS)
        if(NOT alias_target)
          get_target_property(target_type ${target} TYPE)
          if(target_type STREQUAL "EXECUTABLE")
            target_sources(${target} PRIVATE $<TARGET_OBJECTS:msvc_abort_behavior>)
          endif()
        endif()
      endif()
    endif()
  endmacro()
endif()

# Traverse to main
add_subdirectory(main)
