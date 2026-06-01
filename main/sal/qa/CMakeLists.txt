cmake_minimum_required(VERSION 3.15)
project(sal_qa LANGUAGES CXX)

# Download and compile Google Test
include(FetchContent)
FetchContent_Declare(
  googletest
  URL https://github.com/google/googletest/archive/refs/tags/release-1.12.1.tar.gz
)
# For Windows, prevent overriding compiler settings
set(gtest_force_shared_crt ON CACHE BOOL "" FORCE)
FetchContent_MakeAvailable(googletest)

enable_testing()

# Common test include directories
set(SAL_QA_INCLUDES
  ${CMAKE_CURRENT_SOURCE_DIR}/inc
  ${CMAKE_SOURCE_DIR}/main/sal/inc
  ${CMAKE_SOURCE_DIR}/main/sal/inc/pch
  ${CMAKE_BINARY_DIR}/main/sal/inc
)

# Helper function to define a test executable
function(add_sal_test TEST_NAME SOURCES INCLUDES)
  add_executable(${TEST_NAME} ${SOURCES})
  target_include_directories(${TEST_NAME} PRIVATE ${INCLUDES})
  target_link_libraries(${TEST_NAME} PRIVATE
    sal
    gtest
  )
  # Use standard C++17 properties
  set_target_properties(${TEST_NAME} PROPERTIES
    CXX_STANDARD 17
    CXX_STANDARD_REQUIRED ON
  )
  add_test(NAME ${TEST_NAME} COMMAND ${TEST_NAME})
endfunction()

# 1. Mutex Test
add_sal_test(sal_test_mutex
  osl/mutex/osl_Mutex.cxx
  "${SAL_QA_INCLUDES};${CMAKE_CURRENT_SOURCE_DIR}/osl/mutex"
)

# 2. Condition Test
add_sal_test(sal_test_condition
  osl/condition/osl_Condition.cxx
  "${SAL_QA_INCLUDES};${CMAKE_CURRENT_SOURCE_DIR}/osl/condition"
)

# 3. Thread Test
add_sal_test(sal_test_thread
  osl/thread/test_thread.cxx
  "${SAL_QA_INCLUDES};${CMAKE_CURRENT_SOURCE_DIR}/osl/thread"
)

# 4. File Test
add_sal_test(sal_test_file
  osl/file/osl_File.cxx
  "${SAL_QA_INCLUDES};${CMAKE_CURRENT_SOURCE_DIR}/osl/file"
)

# 5. OUString Test
add_sal_test(sal_test_oustring
  rtl/oustring/rtl_OUString2.cxx
  "${SAL_QA_INCLUDES};${CMAKE_CURRENT_SOURCE_DIR}/rtl/oustring"
)

# 6. Simple Test (non-gtest)
add_executable(sal_test_simple test_simple.cxx)
target_include_directories(sal_test_simple PRIVATE ${SAL_QA_INCLUDES})
target_link_libraries(sal_test_simple PRIVATE sal)
set_target_properties(sal_test_simple PROPERTIES
  CXX_STANDARD 17
  CXX_STANDARD_REQUIRED ON
)

# Diagnostic: GTest only
add_executable(test_gtest_only test_gtest_simple.cxx)
target_include_directories(test_gtest_only PRIVATE ${SAL_QA_INCLUDES})
target_link_libraries(test_gtest_only PRIVATE gtest)
set_target_properties(test_gtest_only PROPERTIES
  CXX_STANDARD 17
  CXX_STANDARD_REQUIRED ON
)

# Diagnostic: GTest and sal
add_executable(test_gtest_and_sal test_gtest_simple.cxx)
target_include_directories(test_gtest_and_sal PRIVATE ${SAL_QA_INCLUDES})
target_link_libraries(test_gtest_and_sal PRIVATE sal gtest)
set_target_properties(test_gtest_and_sal PROPERTIES
  CXX_STANDARD 17
  CXX_STANDARD_REQUIRED ON
)

# Diagnostic: Static ctor and sal
add_executable(test_static_ctor test_static_ctor.cxx)
target_include_directories(test_static_ctor PRIVATE ${SAL_QA_INCLUDES})
target_link_libraries(test_static_ctor PRIVATE sal)
set_target_properties(test_static_ctor PROPERTIES
  CXX_STANDARD 17
  CXX_STANDARD_REQUIRED ON
)

# Diagnostic: Debug hang helper
add_executable(debug_hang debug_hang.cxx)
target_link_libraries(debug_hang PRIVATE dbghelp)
set_target_properties(debug_hang PROPERTIES
  CXX_STANDARD 17
  CXX_STANDARD_REQUIRED ON
)




