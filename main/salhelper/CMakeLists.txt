cmake_minimum_required(VERSION 3.15)
project(salhelper LANGUAGES CXX)

set(SALHELPER_SOURCES
  source/condition.cxx
  source/dynload.cxx
  source/simplereferenceobject.cxx
)

add_library(salhelper SHARED
  ${SALHELPER_SOURCES}
)

target_compile_definitions(salhelper PRIVATE
  SALHELPER_DLLIMPLEMENTATION
)

# Use standard C++17 properties
set_target_properties(salhelper PROPERTIES
  CXX_STANDARD 17
  CXX_STANDARD_REQUIRED ON
)

if(WIN32)
  set_target_properties(salhelper PROPERTIES
    OUTPUT_NAME "salhelper"
    WINDOWS_EXPORT_ALL_SYMBOLS TRUE
  )
else()
  set_target_properties(salhelper PROPERTIES OUTPUT_NAME "uno_salhelper")
endif()

target_include_directories(salhelper PUBLIC
  ${CMAKE_CURRENT_SOURCE_DIR}/inc
)

target_link_libraries(salhelper PUBLIC
  sal
)
