cmake_minimum_required(VERSION 3.15)
project(vcl LANGUAGES C CXX)

set(CMAKE_CXX_STANDARD 20)
set(CMAKE_CXX_STANDARD_REQUIRED ON)

# Include generated C++ sources list
include(vcl_sources.cmake)

set(VCL_TARGET_SOURCES)
foreach(SRC ${VCL_SOURCES})
  if(WIN32)
    # Exclude other platforms' and UNIX-only rendering sources on Windows
    if(NOT SRC MATCHES "^aqua/" AND NOT SRC MATCHES "^os2/" AND NOT SRC MATCHES "^unx/" AND NOT SRC MATCHES "^source/glyphs/")
      list(APPEND VCL_TARGET_SOURCES ${SRC})
    endif()
  else()
    if(NOT SRC MATCHES "^win/" AND NOT SRC MATCHES "^os2/")
      list(APPEND VCL_TARGET_SOURCES ${SRC})
    endif()
  endif()
endforeach()

list(APPEND VCL_TARGET_SOURCES source/gdi/icu_bidi_stub.cxx)

add_library(vcl STATIC ${VCL_TARGET_SOURCES})

# Target compile definitions
target_compile_definitions(vcl PRIVATE
  VCL_DLLIMPLEMENTATION
  CUI_DLL_NAME="cui"
)

# Target include directories
target_include_directories(vcl PRIVATE
  inc
  inc/pch
  ../solenv/inc
  ../tools/inc
  ../basegfx/inc
  ../comphelper/inc
  ../unotools/inc
  ../svl/inc
  ../sot/inc
  ../i18npool/inc
  ../i18nutil/inc
  ../vos/inc
  ../jvmaccess/inc
  ../ucbhelper/inc
  ../o3tl/inc
  source/glyphs
  source/gdi
  source/window
  ${CMAKE_BINARY_DIR}/main/solver/inc
)

# Link dependent libraries
target_link_libraries(vcl PRIVATE
  sal
  cppu
  cppuhelper
)

# Add dependencies on header generation targets
add_dependencies(vcl
  udkapi_headers
  offapi_headers
)
