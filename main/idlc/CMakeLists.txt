cmake_minimum_required(VERSION 3.15)
project(idlc LANGUAGES CXX)

# Fetch or find Bison and Flex
if(WIN32)
  include(FetchContent)
  FetchContent_Declare(
    win_flex_bison
    URL https://github.com/lexxmark/winflexbison/releases/download/v2.5.25/win_flex_bison-2.5.25.zip
  )
  FetchContent_GetProperties(win_flex_bison)
  if(NOT win_flex_bison_POPULATED)
    FetchContent_Populate(win_flex_bison)
  endif()
  
  set(BISON_EXECUTABLE "${win_flex_bison_SOURCE_DIR}/win_bison.exe")
  set(FLEX_EXECUTABLE "${win_flex_bison_SOURCE_DIR}/win_flex.exe")
else()
  find_package(BISON REQUIRED)
  find_package(FLEX REQUIRED)
endif()

# Define custom commands for Bison and Flex
add_custom_command(
  OUTPUT ${CMAKE_CURRENT_BINARY_DIR}/parser.cxx ${CMAKE_CURRENT_BINARY_DIR}/parser.hxx
  COMMAND ${BISON_EXECUTABLE} -d -o ${CMAKE_CURRENT_BINARY_DIR}/parser.cxx ${CMAKE_CURRENT_SOURCE_DIR}/source/parser.y
  DEPENDS ${CMAKE_CURRENT_SOURCE_DIR}/source/parser.y
  COMMENT "Generating parser.cxx and parser.hxx using Bison"
)

add_custom_command(
  OUTPUT ${CMAKE_CURRENT_BINARY_DIR}/scanner.cxx
  COMMAND ${FLEX_EXECUTABLE} -o ${CMAKE_CURRENT_BINARY_DIR}/scanner.cxx ${CMAKE_CURRENT_SOURCE_DIR}/source/scanner.ll
  DEPENDS ${CMAKE_CURRENT_SOURCE_DIR}/source/scanner.ll ${CMAKE_CURRENT_BINARY_DIR}/parser.hxx
  COMMENT "Generating scanner.cxx using Flex"
)

set(IDLC_SOURCES
  source/wrap_scanner.cxx
  source/wrap_parser.cxx
  source/idlcmain.cxx
  source/idlc.cxx
  source/idlccompile.cxx
  source/idlcproduce.cxx
  source/errorhandler.cxx
  source/options.cxx
  source/fehelper.cxx
  source/astdeclaration.cxx
  source/astscope.cxx
  source/aststack.cxx
  source/astdump.cxx
  source/astinterface.cxx
  source/aststruct.cxx
  source/aststructinstance.cxx
  source/astoperation.cxx
  source/astconstant.cxx
  source/astenum.cxx
  source/astarray.cxx
  source/astunion.cxx
  source/astexpression.cxx
  source/astservice.cxx
  
  # Include generated files in the source list so CMake knows to build them,
  # but mark them as HEADER_FILE_ONLY so they are not compiled as separate translation units.
  ${CMAKE_CURRENT_BINARY_DIR}/parser.cxx
  ${CMAKE_CURRENT_BINARY_DIR}/scanner.cxx
)



set_source_files_properties(
  ${CMAKE_CURRENT_BINARY_DIR}/parser.cxx
  ${CMAKE_CURRENT_BINARY_DIR}/scanner.cxx
  PROPERTIES HEADER_FILE_ONLY TRUE
)

add_executable(idlc
  ${IDLC_SOURCES}
)

set_target_properties(idlc PROPERTIES
  CXX_STANDARD 17
  CXX_STANDARD_REQUIRED ON
)

target_include_directories(idlc PRIVATE
  ${CMAKE_CURRENT_SOURCE_DIR}/inc
  ${CMAKE_CURRENT_SOURCE_DIR}/inc/pch
  ${CMAKE_CURRENT_SOURCE_DIR}/source
  ${CMAKE_CURRENT_BINARY_DIR}
  ${CMAKE_SOURCE_DIR}/main/registry/inc
)

if(MSVC)
  target_compile_definitions(idlc PRIVATE YY_NO_UNISTD_H)
endif()

target_link_libraries(idlc PRIVATE
  reg
  salhelper
  sal
)

add_dependencies(idlc ucpp)
