cmake_minimum_required(VERSION 3.15)
project(codemaker LANGUAGES C CXX)

# Static Library: codemaker
set(CODEMAKER_SOURCES
  source/codemaker/codemaker.cxx
  source/codemaker/dependencies.cxx
  source/codemaker/exceptiontree.cxx
  source/codemaker/global.cxx
  source/codemaker/options.cxx
  source/codemaker/typemanager.cxx
  source/codemaker/unotype.cxx
)

add_library(codemaker STATIC
  ${CODEMAKER_SOURCES}
)

set_target_properties(codemaker PROPERTIES
  CXX_STANDARD 17
  CXX_STANDARD_REQUIRED ON
)

target_include_directories(codemaker PUBLIC
  ${CMAKE_CURRENT_SOURCE_DIR}/inc
  ${CMAKE_SOURCE_DIR}/main/registry/inc
)

target_include_directories(codemaker PRIVATE
  ${CMAKE_CURRENT_SOURCE_DIR}/inc/pch
)

target_link_libraries(codemaker PUBLIC
  sal
)

# Static Library: commoncpp
set(COMMONCPP_SOURCES
  source/commoncpp/commoncpp.cxx
)

add_library(commoncpp STATIC
  ${COMMONCPP_SOURCES}
)

set_target_properties(commoncpp PROPERTIES
  CXX_STANDARD 17
  CXX_STANDARD_REQUIRED ON
)

target_include_directories(commoncpp PUBLIC
  ${CMAKE_CURRENT_SOURCE_DIR}/inc
  ${CMAKE_SOURCE_DIR}/main/registry/inc
)

target_include_directories(commoncpp PRIVATE
  ${CMAKE_CURRENT_SOURCE_DIR}/inc/pch
)

target_link_libraries(commoncpp PUBLIC
  sal
)


# Executable: cppumaker
set(CPPUMAKER_SOURCES
  source/cppumaker/cppumaker.cxx
  source/cppumaker/cppuoptions.cxx
  source/cppumaker/cpputype.cxx
  source/cppumaker/dumputils.cxx
  source/cppumaker/includes.cxx
)

add_executable(cppumaker
  ${CPPUMAKER_SOURCES}
)

set_target_properties(cppumaker PROPERTIES
  CXX_STANDARD 17
  CXX_STANDARD_REQUIRED ON
)

target_include_directories(cppumaker PRIVATE
  ${CMAKE_CURRENT_SOURCE_DIR}/inc
  ${CMAKE_CURRENT_SOURCE_DIR}/inc/pch
  ${CMAKE_SOURCE_DIR}/main/registry/inc
)

target_link_libraries(cppumaker PRIVATE
  codemaker
  commoncpp
  reg
  salhelper
  sal
)
