cmake_minimum_required(VERSION 3.15)
project(ucpp LANGUAGES C)

include(FetchContent)

FetchContent_Declare(
  ucpp_ext
  URL https://storage.googleapis.com/google-code-archive-downloads/v2/code.google.com/ucpp/ucpp-1.3.2.tar.gz
  URL_HASH MD5=0168229624cfac409e766913506961a8
)

FetchContent_MakeAvailable(ucpp_ext)

# Patch nhash.c to initialize 'ls = 0' to avoid MSVC RTC error checks failing.
set(NHASH_C_PATH "${ucpp_ext_SOURCE_DIR}/nhash.c")
if(EXISTS "${NHASH_C_PATH}")
  file(READ "${NHASH_C_PATH}" NHASH_C_CONTENT)
  string(REPLACE "int ls;" "int ls = 0;" NHASH_C_CONTENT "${NHASH_C_CONTENT}")
  file(WRITE "${NHASH_C_PATH}" "${NHASH_C_CONTENT}")
endif()

# Remove the debug 'HELLO FROM MAIN' print from cpp.c
set(CPP_C_PATH "${ucpp_ext_SOURCE_DIR}/cpp.c")
if(EXISTS "${CPP_C_PATH}")
  file(READ "${CPP_C_PATH}" CPP_C_CONTENT)
  string(REPLACE "fprintf(stderr, \"HELLO FROM MAIN\\n\"); fflush(stderr);" "" CPP_C_CONTENT "${CPP_C_CONTENT}")
  file(WRITE "${CPP_C_PATH}" "${CPP_C_CONTENT}")
endif()

# The archive ucpp-1.3.2.tar.gz extracts its contents into a root dir or subfolder.
# Let's define the sources relative to ucpp_ext_SOURCE_DIR.
set(UCPP_SOURCES
  ${ucpp_ext_SOURCE_DIR}/assert.c
  ${ucpp_ext_SOURCE_DIR}/cpp.c
  ${ucpp_ext_SOURCE_DIR}/eval.c
  ${ucpp_ext_SOURCE_DIR}/hash.c
  ${ucpp_ext_SOURCE_DIR}/lexer.c
  ${ucpp_ext_SOURCE_DIR}/macro.c
  ${ucpp_ext_SOURCE_DIR}/mem.c
  ${ucpp_ext_SOURCE_DIR}/nhash.c
)



add_executable(ucpp
  ${UCPP_SOURCES}
)

target_compile_definitions(ucpp PRIVATE
  NO_UCPP_BUF
  UCPP_CONFIG
  STAND_ALONE
)

if(MSVC)
  target_compile_options(ucpp PRIVATE /wd4996 /wd4018 /wd4244 /wd4101)
  target_compile_definitions(ucpp PRIVATE _CRT_SECURE_NO_WARNINGS)
endif()

target_include_directories(ucpp PRIVATE
  ${ucpp_ext_SOURCE_DIR}
)
