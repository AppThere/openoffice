cmake_minimum_required(VERSION 3.15)
project(offapi LANGUAGES)

# Include the list of active IDL files extracted from UnoApi_offapi.mk
include(idl_files.cmake)

set(IDL_FILES)
foreach(REL_IDL ${OFFAPI_IDL_FILES})
  list(APPEND IDL_FILES "${CMAKE_CURRENT_SOURCE_DIR}/${REL_IDL}")
endforeach()

set(URD_FILES)
foreach(IDL_FILE ${IDL_FILES})
  file(RELATIVE_PATH REL_PATH ${CMAKE_CURRENT_SOURCE_DIR} ${IDL_FILE})
  string(REPLACE ".idl" ".urd" URD_REL_PATH ${REL_PATH})
  set(URD_FILE "${CMAKE_CURRENT_BINARY_DIR}/urd/${URD_REL_PATH}")
  
  get_filename_component(URD_DIR ${URD_FILE} DIRECTORY)
  
  add_custom_command(
    OUTPUT ${URD_FILE}
    COMMAND ${CMAKE_COMMAND} -E make_directory ${URD_DIR}
    COMMAND $<TARGET_FILE:idlc> -I ${CMAKE_CURRENT_SOURCE_DIR} -I ${CMAKE_SOURCE_DIR}/main/udkapi -O ${URD_DIR} ${IDL_FILE}
    DEPENDS idlc ${IDL_FILE} udkapi_headers
    COMMENT "Compiling offapi IDL: ${REL_PATH}"
  )
  list(APPEND URD_FILES ${URD_FILE})
endforeach()

# Generate the regmerge response file
set(REG_CMDS_CONTENT "offapi.rdb\n/\n")
foreach(URD_FILE ${URD_FILES})
  set(REG_CMDS_CONTENT "${REG_CMDS_CONTENT}${URD_FILE}\n")
endforeach()
file(WRITE ${CMAKE_CURRENT_BINARY_DIR}/regcmds.txt "${REG_CMDS_CONTENT}")

# Merge URD files into offapi.rdb
add_custom_command(
  OUTPUT ${CMAKE_CURRENT_BINARY_DIR}/offapi.rdb
  COMMAND ${CMAKE_COMMAND} -E remove -f ${CMAKE_CURRENT_BINARY_DIR}/offapi.rdb
  COMMAND $<TARGET_FILE:regmerge> @${CMAKE_CURRENT_BINARY_DIR}/regcmds.txt
  DEPENDS regmerge ${URD_FILES}
  COMMENT "Merging URD files into offapi.rdb"
)

# Output directory for generated headers
set(SOLVER_INC_DIR "${CMAKE_BINARY_DIR}/main/solver/inc")

# Create a marker file to track if headers were generated successfully
set(HEADER_GENERATION_MARKER "${CMAKE_CURRENT_BINARY_DIR}/cppumaker.stamp")

add_custom_command(
  OUTPUT ${HEADER_GENERATION_MARKER}
  COMMAND ${CMAKE_COMMAND} -E make_directory ${SOLVER_INC_DIR}
  COMMAND $<TARGET_FILE:cppumaker> -O ${SOLVER_INC_DIR} -Gc -X ${CMAKE_BINARY_DIR}/main/udkapi/udkapi.rdb ${CMAKE_CURRENT_BINARY_DIR}/offapi.rdb
  COMMAND ${CMAKE_COMMAND} -E touch ${HEADER_GENERATION_MARKER}
  DEPENDS cppumaker ${CMAKE_CURRENT_BINARY_DIR}/offapi.rdb ${CMAKE_BINARY_DIR}/main/udkapi/udkapi.rdb
  COMMENT "Generating C++ UNO headers from offapi.rdb"
)

# Target for other modules to depend on
add_custom_target(offapi_headers
  DEPENDS ${HEADER_GENERATION_MARKER}
)
