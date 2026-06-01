cmake_minimum_required(VERSION 3.15)
project(cppu LANGUAGES C CXX)

set(CPPU_SOURCES
  source/typelib/static_types.cxx
  source/typelib/typelib.cxx
  source/uno/EnvDcp.c
  source/uno/EnvStack.cxx
  source/uno/IdentityMapping.cxx
  source/uno/any.cxx
  source/uno/cascade_mapping.cxx
  source/uno/data.cxx
  source/uno/env_subst.cxx
  source/uno/lbenv.cxx
  source/uno/lbmap.cxx
  source/uno/loadmodule.cxx
  source/uno/sequence.cxx
  source/threadpool/current.cxx
  source/threadpool/jobqueue.cxx
  source/threadpool/thread.cxx
  source/threadpool/threadident.cxx
  source/threadpool/threadpool.cxx
  source/cppu/cppu_opt.cxx
)

add_library(cppu SHARED
  ${CPPU_SOURCES}
)
add_dependencies(cppu udkapi_headers)

# Use standard C++17 properties
set_target_properties(cppu PROPERTIES
  CXX_STANDARD 17
  CXX_STANDARD_REQUIRED ON
)

if(WIN32)
  set_target_properties(cppu PROPERTIES
    OUTPUT_NAME "cppu3"
    WINDOWS_EXPORT_ALL_SYMBOLS TRUE
  )
else()
  set_target_properties(cppu PROPERTIES OUTPUT_NAME "uno_cppu")
endif()

target_include_directories(cppu PUBLIC
  ${CMAKE_CURRENT_SOURCE_DIR}/inc
  ${CMAKE_BINARY_DIR}/main/solver/inc
)

target_include_directories(cppu PRIVATE
  ${CMAKE_CURRENT_SOURCE_DIR}/inc/pch
  ${CMAKE_CURRENT_SOURCE_DIR}/source
  ${CMAKE_CURRENT_SOURCE_DIR}/source/uno
  ${CMAKE_CURRENT_SOURCE_DIR}/source/threadpool
)

target_link_libraries(cppu PUBLIC
  sal
  boost_headers
)

# Build purpenvhelper
set(PURPENV_SOURCES
  source/helper/purpenv/helper_purpenv_Environment.cxx
  source/helper/purpenv/helper_purpenv_Mapping.cxx
  source/helper/purpenv/helper_purpenv_Proxy.cxx
)

add_library(purpenvhelper SHARED
  ${PURPENV_SOURCES}
)

set_target_properties(purpenvhelper PROPERTIES
  CXX_STANDARD 17
  CXX_STANDARD_REQUIRED ON
)

if(WIN32)
  set_target_properties(purpenvhelper PROPERTIES
    OUTPUT_NAME "purpenvhelper3MSC"
    WINDOWS_EXPORT_ALL_SYMBOLS TRUE
  )
else()
  set_target_properties(purpenvhelper PROPERTIES OUTPUT_NAME "uno_purpenvhelper")
endif()

add_dependencies(purpenvhelper udkapi_headers)

target_include_directories(purpenvhelper PRIVATE
  ${CMAKE_CURRENT_SOURCE_DIR}/source/helper/purpenv
  ${CMAKE_CURRENT_SOURCE_DIR}/inc/pch
  ${CMAKE_CURRENT_SOURCE_DIR}/inc
  ${CMAKE_CURRENT_SOURCE_DIR}/source
)

target_link_libraries(purpenvhelper PUBLIC
  cppu
  sal
)
