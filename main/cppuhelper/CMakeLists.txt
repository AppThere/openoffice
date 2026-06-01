cmake_minimum_required(VERSION 3.15)
project(cppuhelper LANGUAGES C CXX)

set(CPPUHELPER_SOURCES
  source/findsofficepath.c
  source/access_control.cxx
  source/bootstrap.cxx
  source/component.cxx
  source/component_context.cxx
  source/exc_thrower.cxx
  source/factory.cxx
  source/implbase.cxx
  source/implbase_ex.cxx
  source/implementationentry.cxx
  source/interfacecontainer.cxx
  source/macro_expander.cxx
  source/primeweak.cxx
  source/propertysetmixin.cxx
  source/propshlp.cxx
  source/servicefactory.cxx
  source/stdidlclass.cxx
  source/shlib.cxx
  source/tdmgr.cxx
  source/typeprovider.cxx
  source/unourl.cxx
  source/weak.cxx
)

add_library(cppuhelper SHARED
  ${CPPUHELPER_SOURCES}
)

set_target_properties(cppuhelper PROPERTIES
  CXX_STANDARD 17
  CXX_STANDARD_REQUIRED ON
)

if(WIN32)
  set_target_properties(cppuhelper PROPERTIES
    OUTPUT_NAME "cppuhelper3MSC"
    WINDOWS_EXPORT_ALL_SYMBOLS TRUE
  )
else()
  set_target_properties(cppuhelper PROPERTIES OUTPUT_NAME "uno_cppuhelper")
endif()

target_include_directories(cppuhelper PUBLIC
  ${CMAKE_CURRENT_SOURCE_DIR}/inc
  ${CMAKE_BINARY_DIR}/main/solver/inc # Path where UNO API generated headers are placed
)

target_include_directories(cppuhelper PRIVATE
  ${CMAKE_CURRENT_SOURCE_DIR}/source
  ${CMAKE_CURRENT_SOURCE_DIR}/inc/pch
)

target_compile_definitions(cppuhelper PRIVATE
  CPPUHELPER_DLLIMPLEMENTATION
)

target_link_libraries(cppuhelper PUBLIC
  cppu
  salhelper
  sal
)

if(WIN32)
  target_link_libraries(cppuhelper PRIVATE
    advapi32
  )
endif()

# Ensure C++ UNO API headers are generated before compiling cppuhelper
add_dependencies(cppuhelper udkapi_headers)

if(TARGET gtest)
  add_executable(cppuhelper_ifcontainer
    qa/ifcontainer/cppu_ifcontainer.cxx
    qa/ifcontainer/main.cxx
  )
  target_include_directories(cppuhelper_ifcontainer PRIVATE
    ${CMAKE_CURRENT_SOURCE_DIR}/inc
    ${CMAKE_CURRENT_SOURCE_DIR}/inc/pch
  )
  target_link_libraries(cppuhelper_ifcontainer PRIVATE
    cppuhelper
    cppu
    sal
    gtest
  )
  set_target_properties(cppuhelper_ifcontainer PROPERTIES
    CXX_STANDARD 17
    CXX_STANDARD_REQUIRED ON
  )
  add_test(NAME cppuhelper_ifcontainer COMMAND cppuhelper_ifcontainer)
  add_dependencies(cppuhelper_ifcontainer udkapi_headers)

  add_executable(cppuhelper_unourl
    qa/unourl/cppu_unourl.cxx
  )
  target_include_directories(cppuhelper_unourl PRIVATE
    ${CMAKE_CURRENT_SOURCE_DIR}/inc
    ${CMAKE_CURRENT_SOURCE_DIR}/inc/pch
  )
  target_link_libraries(cppuhelper_unourl PRIVATE
    cppuhelper
    cppu
    sal
    gtest
    gtest_main
  )
  set_target_properties(cppuhelper_unourl PROPERTIES
    CXX_STANDARD 17
    CXX_STANDARD_REQUIRED ON
  )
  add_test(NAME cppuhelper_unourl COMMAND cppuhelper_unourl)
  add_dependencies(cppuhelper_unourl udkapi_headers)
endif()
