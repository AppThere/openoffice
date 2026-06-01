cmake_minimum_required(VERSION 3.15)
project(registry LANGUAGES C CXX)

set(REG_SOURCES
  source/regimpl.cxx
  source/regkey.cxx
  source/registry.cxx
  source/keyimpl.cxx
  source/reflread.cxx
  source/reflwrit.cxx
)

add_library(reg SHARED
  ${REG_SOURCES}
)

set_target_properties(reg PROPERTIES
  CXX_STANDARD 17
  CXX_STANDARD_REQUIRED ON
)

if(WIN32)
  set_target_properties(reg PROPERTIES
    OUTPUT_NAME "reg3"
    WINDOWS_EXPORT_ALL_SYMBOLS TRUE
  )
else()
  set_target_properties(reg PROPERTIES OUTPUT_NAME "uno_reg")
endif()

target_include_directories(reg PUBLIC
  ${CMAKE_CURRENT_SOURCE_DIR}/inc
)

target_include_directories(reg PRIVATE
  ${CMAKE_CURRENT_SOURCE_DIR}/source
  ${CMAKE_CURRENT_SOURCE_DIR}/inc/pch
)

target_compile_definitions(reg PRIVATE
  REGISTRY_DLLIMPLEMENTATION
)

target_link_libraries(reg PUBLIC
  sal
  store
)

# Executable: regmerge
add_executable(regmerge
  tools/regmerge.cxx
  tools/fileurl.cxx
  tools/options.cxx
)

set_target_properties(regmerge PROPERTIES
  CXX_STANDARD 17
  CXX_STANDARD_REQUIRED ON
)

target_include_directories(regmerge PRIVATE
  ${CMAKE_CURRENT_SOURCE_DIR}/inc
  ${CMAKE_CURRENT_SOURCE_DIR}/inc/pch
)

target_link_libraries(regmerge PRIVATE
  reg
  sal
)

# Executable: regview
add_executable(regview
  tools/regview.cxx
  tools/fileurl.cxx
  tools/options.cxx # Include options.cxx as it handles standard command line options
)

set_target_properties(regview PROPERTIES
  CXX_STANDARD 17
  CXX_STANDARD_REQUIRED ON
)

target_include_directories(regview PRIVATE
  ${CMAKE_CURRENT_SOURCE_DIR}/inc
  ${CMAKE_CURRENT_SOURCE_DIR}/inc/pch
)

target_link_libraries(regview PRIVATE
  reg
  sal
)
