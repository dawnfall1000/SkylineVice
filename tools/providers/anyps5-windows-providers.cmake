# Load with CMAKE_PROJECT_Relinker_INCLUDE when configuring the pinned AnyPS5.
if(NOT WIN32)
    return()
endif()

function(skylinevice_add_audio_out2_bridge)
    set(provider_rel "core/libs/prx/libSceAudioOut/src")
    set(provider_src "${CMAKE_SOURCE_DIR}/${provider_rel}")
    set(overlay "${CMAKE_BINARY_DIR}/skylinevice-provider-src")
    set(overlay_src "${overlay}/${provider_rel}")
    set(patch "${CMAKE_CURRENT_FUNCTION_LIST_DIR}/audio-out2-anyps5.patch")
    set(legacy_patch "${CMAKE_CURRENT_FUNCTION_LIST_DIR}/audio-out-sdl3-anyps5.patch")
    set(advance_patch "${CMAKE_CURRENT_FUNCTION_LIST_DIR}/audio-out2-advance-live-anyps5.patch")
    set(witness_patch "${CMAKE_CURRENT_FUNCTION_LIST_DIR}/audio-out2-port-witness-anyps5.patch")
    set_property(DIRECTORY APPEND PROPERTY CMAKE_CONFIGURE_DEPENDS "${patch}" "${legacy_patch}" "${advance_patch}" "${witness_patch}")

    find_package(Git REQUIRED)
    execute_process(
        COMMAND "${GIT_EXECUTABLE}" rev-parse HEAD
        WORKING_DIRECTORY "${CMAKE_SOURCE_DIR}"
        OUTPUT_VARIABLE revision OUTPUT_STRIP_TRAILING_WHITESPACE
        COMMAND_ERROR_IS_FATAL ANY
    )
    if(NOT revision STREQUAL "184c5100c16702818cf09639a47ff1b17024943a")
        message(FATAL_ERROR "The SDL3 AudioOut2 bridge requires the pinned AnyPS5 revision")
    endif()

    # Patch fresh inputs on every configure, preserving the checkout and its edits.
    # Separate scratch and source paths keep unchanged provider objects up to date.
    set(scratch "${overlay}/patch-input")
    foreach(name IN ITEMS AudioOut.cpp AudioOut2Context.cpp AudioOut2Internal.hpp AudioOut2Port.cpp)
        configure_file("${provider_src}/${name}" "${scratch}/${provider_rel}/${name}" COPYONLY)
    endforeach()
    foreach(provider_patch IN ITEMS "${patch}" "${legacy_patch}" "${advance_patch}" "${witness_patch}")
        execute_process(
            COMMAND "${CMAKE_COMMAND}" -E env "GIT_CEILING_DIRECTORIES=${overlay}"
                "${GIT_EXECUTABLE}" apply --no-index "${provider_patch}"
            WORKING_DIRECTORY "${scratch}"
            COMMAND_ERROR_IS_FATAL ANY
        )
    endforeach()
    file(GLOB provider_files CONFIGURE_DEPENDS "${provider_src}/*")
    foreach(source IN LISTS provider_files)
        get_filename_component(name "${source}" NAME)
        if(name STREQUAL "AudioOut.cpp" OR name STREQUAL "AudioOut2Context.cpp" OR name STREQUAL "AudioOut2Internal.hpp" OR name STREQUAL "AudioOut2Port.cpp")
            configure_file("${scratch}/${provider_rel}/${name}" "${overlay_src}/${name}" COPYONLY)
        else()
            configure_file("${source}" "${overlay_src}/${name}" COPYONLY)
        endif()
    endforeach()

    # All of this provider's translation units need the same private context layout.
    get_target_property(sources libSceAudioOut SOURCES)
    list(TRANSFORM sources REPLACE "^${provider_src}/" "${overlay_src}/")
    if(NOT "${overlay_src}/AudioOut2Context.cpp" IN_LIST sources)
        message(FATAL_ERROR "AnyPS5 libSceAudioOut source layout changed")
    endif()
    set_property(TARGET libSceAudioOut PROPERTY SOURCES "${sources}")
endfunction()

cmake_language(DEFER CALL skylinevice_add_audio_out2_bridge)

function(skylinevice_add_apr_physical_backing_bridge)
    set(apr "core/libs/prx/libkernel/Apr/src/Apr.cpp")
    set(overlay "${CMAKE_BINARY_DIR}/skylinevice-provider-src")
    set(scratch "${overlay}/apr-patch-input")
    set(patch "${CMAKE_CURRENT_FUNCTION_LIST_DIR}/apr-physical-backing-anyps5.patch")
    set_property(DIRECTORY APPEND PROPERTY CMAKE_CONFIGURE_DEPENDS "${patch}")

    configure_file("${CMAKE_SOURCE_DIR}/${apr}" "${scratch}/${apr}" COPYONLY)
    find_package(Git REQUIRED)
    execute_process(
        COMMAND "${CMAKE_COMMAND}" -E env "GIT_CEILING_DIRECTORIES=${overlay}"
            "${GIT_EXECUTABLE}" apply --no-index "${patch}"
        WORKING_DIRECTORY "${scratch}"
        COMMAND_ERROR_IS_FATAL ANY
    )
    configure_file("${scratch}/${apr}" "${overlay}/${apr}" COPYONLY)
    get_target_property(sources libkernel SOURCES)
    list(FIND sources "${CMAKE_SOURCE_DIR}/${apr}" apr_index)
    if(apr_index LESS 0)
        message(FATAL_ERROR "AnyPS5 libkernel APR source layout changed")
    endif()
    list(REMOVE_AT sources ${apr_index})
    list(INSERT sources ${apr_index} "${overlay}/${apr}")
    set_property(TARGET libkernel PROPERTY SOURCES "${sources}")

    if(MINGW)
        # Append the host-only slot after the pinned provider's 2180 exports.
        # Keep GNU's automatic exports active when supplying an explicit ordinal.
        set(exports "${overlay}/apr-physical-backing.def")
        file(GENERATE OUTPUT "${exports}" CONTENT
            "EXPORTS\n    skylinevice_open_registered_apr_backing_nid_no_patch @2181\n")
        target_sources(libkernel PRIVATE "${exports}")
        target_link_options(libkernel PRIVATE "LINKER:--export-all-symbols")
    endif()
endfunction()

cmake_language(DEFER CALL skylinevice_add_apr_physical_backing_bridge)

function(skylinevice_add_video_out_close_bridge)
    set(output "core/libs/prx/libSceVideoOut/src/Output.cpp")
    set(overlay "${CMAKE_BINARY_DIR}/skylinevice-provider-src")
    set(scratch "${overlay}/video-out-patch-input")
    set(patch "${CMAKE_CURRENT_FUNCTION_LIST_DIR}/videoout-close-anyps5.patch")
    set_property(DIRECTORY APPEND PROPERTY CMAKE_CONFIGURE_DEPENDS "${patch}")

    configure_file("${CMAKE_SOURCE_DIR}/${output}" "${scratch}/${output}" COPYONLY)
    find_package(Git REQUIRED)
    execute_process(
        COMMAND "${CMAKE_COMMAND}" -E env "GIT_CEILING_DIRECTORIES=${overlay}"
            "${GIT_EXECUTABLE}" apply --no-index "${patch}"
        WORKING_DIRECTORY "${scratch}"
        COMMAND_ERROR_IS_FATAL ANY
    )
    configure_file("${scratch}/${output}" "${overlay}/${output}" COPYONLY)
    get_target_property(sources libSceVideoOut SOURCES)
    list(FIND sources "${CMAKE_SOURCE_DIR}/${output}" output_index)
    if(output_index LESS 0)
        message(FATAL_ERROR "AnyPS5 libSceVideoOut source layout changed")
    endif()
    list(REMOVE_AT sources ${output_index})
    list(INSERT sources ${output_index} "${overlay}/${output}")
    set_property(TARGET libSceVideoOut PROPERTY SOURCES "${sources}")
endfunction()

cmake_language(DEFER CALL skylinevice_add_video_out_close_bridge)

function(skylinevice_add_fixed_host_arena_bridge)
    target_sources(libc PRIVATE "${CMAKE_CURRENT_FUNCTION_LIST_DIR}/fixed-host-arena-anyps5.cpp")
    if(MINGW)
        # Preserve the pinned provider's original 3755 ordinal assignments.
        set(exports "${CMAKE_BINARY_DIR}/skylinevice-fixed-host-arena.def")
        file(GENERATE OUTPUT "${exports}" CONTENT
            "EXPORTS\n    skylinevice_fixed_host_arena_nid_no_patch @3756\n")
        target_sources(libc PRIVATE "${exports}")
        target_link_options(libc PRIVATE "LINKER:--export-all-symbols")
    endif()
endfunction()

cmake_language(DEFER CALL skylinevice_add_fixed_host_arena_bridge)

function(skylinevice_add_reserve_no_overwrite_bridge)
    set(memory "core/libs/prx/libkernel/DirectMemory/DirectMemory.cpp")
    set(overlay "${CMAKE_BINARY_DIR}/skylinevice-provider-src")
    set(scratch "${overlay}/reserve-patch-input")
    set(patch "${CMAKE_CURRENT_FUNCTION_LIST_DIR}/reserve-fixed-no-overwrite-anyps5.patch")
    set_property(DIRECTORY APPEND PROPERTY CMAKE_CONFIGURE_DEPENDS "${patch}")

    configure_file("${CMAKE_SOURCE_DIR}/${memory}" "${scratch}/${memory}" COPYONLY)
    find_package(Git REQUIRED)
    execute_process(
        COMMAND "${CMAKE_COMMAND}" -E env "GIT_CEILING_DIRECTORIES=${overlay}"
            "${GIT_EXECUTABLE}" apply --no-index "${patch}"
        WORKING_DIRECTORY "${scratch}"
        COMMAND_ERROR_IS_FATAL ANY
    )
    configure_file("${scratch}/${memory}" "${overlay}/${memory}" COPYONLY)
    get_target_property(sources libkernel SOURCES)
    list(FIND sources "${CMAKE_SOURCE_DIR}/${memory}" memory_index)
    if(memory_index LESS 0)
        message(FATAL_ERROR "AnyPS5 libkernel DirectMemory source layout changed")
    endif()
    list(REMOVE_AT sources ${memory_index})
    list(INSERT sources ${memory_index} "${overlay}/${memory}")
    set_property(TARGET libkernel PROPERTY SOURCES "${sources}")
endfunction()

cmake_language(DEFER CALL skylinevice_add_reserve_no_overwrite_bridge)
include("${CMAKE_CURRENT_LIST_DIR}/ajm-opus-split-provider.cmake")
include("${CMAKE_CURRENT_LIST_DIR}/../providers/save-data-dialog.cmake")
