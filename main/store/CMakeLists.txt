cmake_minimum_required(VERSION 3.15)
project(store LANGUAGES C CXX)

set(STORE_SOURCES
  source/object.cxx
  source/lockbyte.cxx
  source/storbase.cxx
  source/storbios.cxx
  source/storcach.cxx
  source/stordata.cxx
  source/stordir.cxx
  source/storlckb.cxx
  source/stortree.cxx
  source/storpage.cxx
  source/store.cxx
)

add_library(store SHARED
  ${STORE_SOURCES}
)

# Use standard C++17 properties
set_target_properties(store PROPERTIES
  CXX_STANDARD 17
  CXX_STANDARD_REQUIRED ON
)

if(WIN32)
  set_target_properties(store PROPERTIES
    OUTPUT_NAME "store3"
    WINDOWS_EXPORT_ALL_SYMBOLS TRUE
  )
else()
  set_target_properties(store PROPERTIES OUTPUT_NAME "uno_store")
endif()

# Include directories
target_include_directories(store PUBLIC
  ${CMAKE_CURRENT_SOURCE_DIR}/inc
)

target_include_directories(store PRIVATE
  ${CMAKE_CURRENT_SOURCE_DIR}/source
  ${CMAKE_CURRENT_SOURCE_DIR}/inc/pch
)

# Private definitions
target_compile_definitions(store PRIVATE
  STORE_DLLIMPLEMENTATION
)

# Link libraries
target_link_libraries(store PUBLIC
  sal
)
