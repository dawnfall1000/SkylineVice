# Keep both AJM provider aliases on the same private batch/decoder implementation.
function(skylinevice_add_ajm_opus_split_adapter)
    set(ajm "core/libs/prx/libSceAjm.native/src/Ajm.cpp")
    set(overlay "${CMAKE_BINARY_DIR}/skylinevice-provider-src")
    set(scratch "${overlay}/ajm-patch-input")
    set(patch "${CMAKE_CURRENT_FUNCTION_LIST_DIR}/ajm-opus-split-anyps5.patch")
    set_property(DIRECTORY APPEND PROPERTY CMAKE_CONFIGURE_DEPENDS "${patch}")

    find_package(Git REQUIRED)
    execute_process(COMMAND "${GIT_EXECUTABLE}" rev-parse HEAD
        WORKING_DIRECTORY "${CMAKE_SOURCE_DIR}"
        OUTPUT_VARIABLE revision OUTPUT_STRIP_TRAILING_WHITESPACE COMMAND_ERROR_IS_FATAL ANY)
    if(NOT revision STREQUAL "184c5100c16702818cf09639a47ff1b17024943a")
        message(FATAL_ERROR "The AJM split adapter requires the pinned AnyPS5 revision")
    endif()
    configure_file("${CMAKE_SOURCE_DIR}/${ajm}" "${scratch}/${ajm}" COPYONLY)
    execute_process(COMMAND "${CMAKE_COMMAND}" -E env "GIT_CEILING_DIRECTORIES=${overlay}"
        "${GIT_EXECUTABLE}" apply --no-index "${patch}"
        WORKING_DIRECTORY "${scratch}" COMMAND_ERROR_IS_FATAL ANY)
    configure_file("${scratch}/${ajm}" "${overlay}/${ajm}" COPYONLY)

    foreach(target IN ITEMS libSceAjm libSceAjm.native)
        get_target_property(sources "${target}" SOURCES)
        list(FIND sources "${CMAKE_SOURCE_DIR}/${ajm}" index)
        if(index LESS 0)
            message(FATAL_ERROR "AnyPS5 ${target} source layout changed")
        endif()
        list(REMOVE_AT sources ${index})
        list(INSERT sources ${index} "${overlay}/${ajm}")
        set_property(TARGET "${target}" PROPERTY SOURCES "${sources}")
    endforeach()
endfunction()

cmake_language(DEFER CALL skylinevice_add_ajm_opus_split_adapter)
