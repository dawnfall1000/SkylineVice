# Retail save provider: no-space notice and fresh-install enumeration

Evidence is static unless noted. ELF virtual addresses below; add `0x10000` for PE RVAs. Provider pin: `184c5100c16702818cf09639a47ff1b17024943a`.

## No-space notice

`065695C0` is registered by the save subsystem and runs only on `0x809F000A` (`NO_SPACE_FS`). At `0656976F`, the title opens a mode-3 system notice: header size `0x98`, display type `1`, `+0x40` points at a zeroed animation record, `+0x48` points at a temporary message record, and `+0x58` points at a record with leading dword `8`. The fields that stock AnyPS5 treats as `items.dir_names` and `dir_names_num` are the message pointer and text-present flag, not a save-slot list.

The provider overlay recognizes this exact shape and reads only the 4-byte notice discriminator via guest copy. It skips the list decoder, retains no title pointers, clears its selected directory, and returns success **for opening the notice**, with status `FINISHED=3`. It does not create a save or change the real mount error. Other dialog opens continue through the pinned decoder. `085C06FA` polls status, publishes it at `0E428260`, and clears busy bit 4 for status 3. `0656966B` stops retrying when status is not 2. There is no guest Close in this path. This is a headless response, not an interactive UI presenter.

The registry leaves the four dialog NIDs unscoped; patch both alias DLLs (`libSceSaveDataDialog.native.prx`, `libSceSaveDataDialog.prx`). Each alias compiles its own instance, so keep the init/open/poll/terminate bindings together. Kyty uses the same nominal `items` layout; this retail-specific arm is not inferred from Kyty.

## Fresh install and the state-13 wait

1. `065901C0` advances ring state 0 to state 1, writes `[0C0430B0]=3`, and schedules its job. At `0659035C` it calls `06572760` when using the state-machine arm instead of draining the alternate receipt queue. The dispatcher case 1 (`065728B2`) calls `0656D5B0`.
2. The admitted-user enumeration arm `0656E366` resets mailbox receipt `0E06197C`, error `0E061958` and accumulated count `0E061970`. It supplies the user, a 32-entry result capacity, mode 1, the callback `084057E0` at `0E061930`, and schedules the callback at `0656E414`. This is a stock asynchronous worker, not a synchronous call to a dialog.
3. `084057E0` calls `sceSaveDataDirNameSearch` at `08405A22` (PLT `08F672C0`, NID `dyIhnXq-0SM`, registry `libSceSaveData.native.prx`). The request is a null title ID, pattern `SAVEDATA%`, `MTIME=3`, descending `1`. The pinned provider copies both blocks, zeros `hit_num` and `set_num`, copies them back, and returns `SAVE_DATA_OK` if `_sd` is missing. If `_sd` exists with no matching directories, it also returns success with both counts zero. Search does not create `_sd`; the separate save-memory get/setup/set branch uses `_sd_mem`. The real provider, not a new return-zero shim, satisfies enumeration. Kyty also reports empty success for a valid local user but scopes storage per user/title and filters directory metadata; don't infer identical behavior for populated stores.
4. Even with zero hits the title executes its save-memory metadata arm; absent memory can exercise setup/retry, and neither branch gates the enumeration receipt on successful metadata I/O. Zero hits branch at `08405DC5` to retirement, then `08407296` sets `[0E06197C]=1`. With no receipt error `0656E4DD` publishes `[0C31F5E8]=[0E061970]=0`. `06572760` next takes its zero-count branch at `0657287A`, and `065903B9/CC` publish `[0C0430B0]=4`, which releases the `0449AF32` wait. The independently selected `03DAEE38` consumer may sample the zero count before this wait.

This proves the provider's empty-install answer and its stock continuation, conditional on the title reaching the admitted-user worker. It does not witness the selected session/user branch or the actual worker running on a normal boot. Record Search EAX/hit/set at `08405A27`, worker `0E06197C`/`0E061958`, count at `03DAEE38`, and state at `065903CC`/`0449AF32` on the next authorized normal integration boot.

## Verification

Run `py -3.12 -B tools/providers/check-retail-save-data.py D:/SkylineVice` from this worktree for ELF byte checks, matching relink imports, and the fresh-root provider source contract. Configure the normal pinned AnyPS5 Windows build with the repository provider include and `BUILD_TESTING=OFF`. Build both final `core/libs/libs/libSceSaveDataDialog[.native].prx` targets (not the unpatched DLL targets), then stage both **only** into the integrator's private `libs` directory. Do not copy to `target/ps5-boot-current/libs`.
