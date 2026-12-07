# Included by the Windows provider bridge; never patch the AnyPS5 checkout.
include_guard(GLOBAL)
if(NOT WIN32)
    return()
endif()

function(skylinevice_add_retail_save_dialog_bridge)
    set(source "core/libs/prx/libSceSaveDataDialog.native/Export.cpp")
    set(overlay "${CMAKE_BINARY_DIR}/skylinevice-provider-src")
    set(scratch "${overlay}/save-dialog-patch-input")
    set(patch "${CMAKE_CURRENT_FUNCTION_LIST_DIR}/save-data-dialog-no-space-anyps5.patch")
    set_property(DIRECTORY APPEND PROPERTY CMAKE_CONFIGURE_DEPENDS "${patch}")

    configure_file("${CMAKE_SOURCE_DIR}/${source}" "${scratch}/${source}" COPYONLY)
    find_package(Git REQUIRED)
    execute_process(
        COMMAND "${CMAKE_COMMAND}" -E env "GIT_CEILING_DIRECTORIES=${overlay}"
            "${GIT_EXECUTABLE}" apply --no-index "${patch}"
        WORKING_DIRECTORY "${scratch}"
        COMMAND_ERROR_IS_FATAL ANY
    )
    configure_file("${scratch}/${source}" "${overlay}/${source}" COPYONLY)

    # Both aliases compile the same translation unit, each with its own status.
    foreach(target IN ITEMS libSceSaveDataDialog libSceSaveDataDialog.native)
        get_target_property(sources ${target} SOURCES)
        list(FIND sources "${CMAKE_SOURCE_DIR}/${source}" source_index)
        if(source_index LESS 0)
            message(FATAL_ERROR "AnyPS5 ${target} Export.cpp source layout changed")
        endif()
        list(REMOVE_AT sources ${source_index})
        list(INSERT sources ${source_index} "${overlay}/${source}")
        set_property(TARGET ${target} PROPERTY SOURCES "${sources}")
    endforeach()
endfunction()

cmake_language(DEFER CALL skylinevice_add_retail_save_dialog_bridge)
