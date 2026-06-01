cmake_minimum_required(VERSION 3.15)
project(sal LANGUAGES C CXX)

# Include modules
include(CheckTypeSize)

# Determine type sizes for typesizes.h
check_type_size(short SIZEOF_SHORT)
check_type_size(int SIZEOF_INT)
check_type_size(long SIZEOF_LONG)
check_type_size("long long" SIZEOF_LONG_LONG)
check_type_size("void*" SIZEOF_POINTER)

# Determine type alignments
if(CMAKE_SIZEOF_VOID_P EQUAL 8)
  set(ALIGNMENT2 2)
  set(ALIGNMENT4 4)
  set(ALIGNMENT8 8)
else()
  set(ALIGNMENT2 2)
  set(ALIGNMENT4 4)
  set(ALIGNMENT8 4)
endif()

# Generate typesizes.h
configure_file(
  ${CMAKE_CURRENT_SOURCE_DIR}/typesizes.h.in
  ${CMAKE_CURRENT_BINARY_DIR}/inc/sal/typesizes.h
)

# Generate udkversion.h
set(UDK_MAJOR "3")
set(UDK_MINOR "2")
set(UDK_MICRO "7")

file(WRITE ${CMAKE_CURRENT_BINARY_DIR}/inc/sal/udkversion.h
  "#ifndef _SAL_UDKVERSION_H_\n"
  "#define _SAL_UDKVERSION_H_\n\n"
  "#define SAL_UDK_MAJOR \"${UDK_MAJOR}\"\n"
  "#define SAL_UDK_MINOR \"${UDK_MINOR}\"\n"
  "#define SAL_UDK_MICRO \"${UDK_MICRO}\"\n\n"
  "#endif // _SAL_UDKVERSION_H_\n"
)

# Common source files
set(SAL_COMMON_SOURCES
  osl/all/debugbase.cxx
  osl/all/filepath.c
  osl/all/loadmodulerelative.cxx
  osl/all/printtrace.cxx
  osl/all/utility.cxx
  
  rtl/source/memory.c
  rtl/source/cipher.c
  rtl/source/crc.c
  rtl/source/digest.c
  rtl/source/random.c
  rtl/source/locale.c
  rtl/source/strimp.c
  rtl/source/hash.cxx
  rtl/source/string.c
  rtl/source/ustring.c
  rtl/source/strbuf.c
  rtl/source/ustrbuf.c
  rtl/source/uuid.cxx
  rtl/source/rtl_process.c
  rtl/source/byteseq.c
  rtl/source/uri.cxx
  rtl/source/bootstrap.cxx
  rtl/source/cmdargs.cxx
  rtl/source/unload.cxx
  rtl/source/logfile.cxx
  rtl/source/tres.c
  rtl/source/debugprint.cxx
  rtl/source/math.cxx
  rtl/source/alloc_global.c
  rtl/source/alloc_cache.c
  rtl/source/alloc_arena.c
  
  textenc/context.c
  textenc/convertbig5hkscs.c
  textenc/converter.c
  textenc/converteuctw.c
  textenc/convertgb18030.c
  textenc/convertiso2022cn.c
  textenc/convertiso2022jp.c
  textenc/convertiso2022kr.c
  textenc/convertsinglebytetobmpunicode.cxx
  textenc/tcvtbyte.c
  textenc/tcvtmb.c
  textenc/tcvtutf7.c
  textenc/tcvtutf8.c
  textenc/tenchelp.c
  textenc/tencinfo.c
  textenc/textcvt.c
  textenc/textenc.cxx
  textenc/unichars.c
  
#  cpprt/operators_new_delete.cxx
)

# Platform specific source files
if(WIN32)
  set(SAL_OS_SOURCES
    osl/w32/conditn.c
    osl/w32/diagnose.c
    osl/w32/dllentry.c
    osl/w32/semaphor.c
    osl/w32/socket.cxx
    osl/w32/interlck.c
    osl/w32/nlsupport.c
    osl/w32/mutex.c
    osl/w32/thread.c
    osl/w32/module.cxx
    osl/w32/process.cxx
    osl/w32/security.c
    osl/w32/profile.cxx
    osl/w32/time.c
    osl/w32/signal.cxx
    osl/w32/pipeimpl.cxx
    osl/w32/pipe.c
    osl/w32/util.c
    osl/w32/libutil.c
    osl/w32/file.cxx
    osl/w32/file_dirvol.cxx
    osl/w32/file_error.c
    osl/w32/file_url.cxx
    osl/w32/tempfile.cxx
    osl/w32/path_helper.cxx
    osl/w32/procimpl.cxx
    osl/w32/salinit.cxx
    
    # Inline dynamic linking thunks for legacy compatibility
    systools/win32/uwinapi/ResolveThunk.cpp
    systools/win32/uwinapi/GetUserDomainA.cpp
    systools/win32/uwinapi/GetUserDomainW.cpp
    systools/win32/uwinapi/SHCreateItemFromParsingName.cpp
  )
else()
  # UNIX: Linux, macOS, Android, iOS
  set(SAL_OS_SOURCES
    osl/unx/conditn.c
    osl/unx/diagnose.c
    osl/unx/semaphor.c
    osl/unx/socket.c
    osl/unx/interlck.c
    osl/unx/mutex.c
    osl/unx/nlsupport.c
    osl/unx/thread.c
    osl/unx/module.c
    osl/unx/process.c
    osl/unx/security.c
    osl/unx/profile.c
    osl/unx/time.c
    osl/unx/signal.c
    osl/unx/pipe.c
    osl/unx/system.c
    osl/unx/util.c
    osl/unx/tempfile.c
    osl/unx/file.cxx
    osl/unx/file_misc.cxx
    osl/unx/file_url.cxx
    osl/unx/file_error_transl.cxx
    osl/unx/file_path_helper.cxx
    osl/unx/file_stat.cxx
    osl/unx/file_volume.cxx
    osl/unx/uunxapi.cxx
    osl/unx/process_impl.cxx
    osl/unx/salinit.cxx
  )
  
  if(APPLE)
    list(APPEND SAL_OS_SOURCES
      osl/unx/osxlocale.cxx
      osl/unx/backtrace.c
    )
  else()
    list(APPEND SAL_OS_SOURCES
      osl/unx/backtrace.c
    )
  endif()
endif()

# Build shared library sal
add_library(sal SHARED
  ${SAL_COMMON_SOURCES}
  ${SAL_OS_SOURCES}
)

# Export macros definition
target_compile_definitions(sal PRIVATE
  _SAL_BUILD
  SAL_DLLPREFIX=""
)
if(MSVC)
  target_compile_definitions(sal PRIVATE _SNPRINTF_H)
endif()

# Library output names
if(WIN32)
  set_target_properties(sal PROPERTIES
    OUTPUT_NAME "sal"
    WINDOWS_EXPORT_ALL_SYMBOLS TRUE
  )
else()
  set_target_properties(sal PROPERTIES OUTPUT_NAME "uno_sal")
endif()

# Include directories
target_include_directories(sal PUBLIC
  ${CMAKE_CURRENT_SOURCE_DIR}/inc
  ${CMAKE_CURRENT_BINARY_DIR}/inc
)

target_include_directories(sal PRIVATE
  ${CMAKE_CURRENT_SOURCE_DIR}/inc/pch
  ${CMAKE_CURRENT_SOURCE_DIR}/osl/inc
  ${CMAKE_CURRENT_SOURCE_DIR}/rtl/source
  ${CMAKE_CURRENT_SOURCE_DIR}/textenc
)

if(WIN32)
  target_include_directories(sal PRIVATE
    ${CMAKE_CURRENT_SOURCE_DIR}/osl/w32
    ${CMAKE_CURRENT_SOURCE_DIR}/systools/win32/uwinapi
  )
else()
  target_include_directories(sal PRIVATE
    ${CMAKE_CURRENT_SOURCE_DIR}/osl/unx
  )
endif()

# Link libraries
if(WIN32)
  target_link_libraries(sal PRIVATE
    advapi32
    ws2_32
    mpr
    shell32
    comdlg32
    user32
    ole32
    shlwapi
  )
else()
  target_link_libraries(sal PRIVATE
    pthread
    dl
  )
  if(APPLE)
    target_link_libraries(sal PRIVATE
      "-framework CoreFoundation"
      "-framework Carbon"
    )
  endif()
endif()

add_subdirectory(qa)

