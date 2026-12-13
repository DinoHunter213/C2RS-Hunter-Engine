/* Set by the build (-DC2_BUILD_ID); host tests build without it. */
#ifndef C2_BUILD_ID
#define C2_BUILD_ID "unknown"
#endif
/* Poll ProcUI without allowing WHBProcIsRunning to shut it down before the
 * session has released its resources. Never return a drawable frame while the
 * application is releasing foreground or in the background. */
static int lifecycle_exiting, lifecycle_suspended_audio;
/* Quit chosen in the menu (not told to exit by ProcUI), and ProcUI's EXITING seen. */
static int lifecycle_self_exit, lifecycle_exit_received;
static void *lifecycle_sim;
static FSCmdBlock lifecycle_cmd;
static FSFileHandle lifecycle_file;
static int lifecycle_log_open;
/* The "Enable logging" setting: off, no log file is opened. */
static int logging_enabled;
static uint32_t lifecycle_home_denied(void *context) {
    (void)context;
    lifecycle_exiting = 1;
    return 0;
}
/* Lines the log file has not taken yet (the card refused the write, e.g. its
 * lock switch is on): the last LIFECYCLE_KEPT are kept and written, oldest
 * first, with the next line that goes through. If the card stays read-only
 * they never reach the file: the open log's own handle may not survive it. */
#define LIFECYCLE_KEPT 64
static char lifecycle_kept[LIFECYCLE_KEPT][192];
static unsigned lifecycle_kept_first, lifecycle_kept_count;
static void lifecycle_checkpoint(const char *message) {
    OSReport("C2 lifecycle: %s\n", message);
    if (!lifecycle_log_open) return;
    if (lifecycle_kept_count == LIFECYCLE_KEPT) { /* full: the oldest goes */
        lifecycle_kept_first = (lifecycle_kept_first + 1) % LIFECYCLE_KEPT;
        --lifecycle_kept_count;
    }
    char *slot = lifecycle_kept[(lifecycle_kept_first + lifecycle_kept_count++) % LIFECYCLE_KEPT];
    int n = snprintf(slot, sizeof(lifecycle_kept[0]), "%s\n", message);
    if (n <= 0 || n >= (int)sizeof(lifecycle_kept[0])) { --lifecycle_kept_count; return; }
    while (lifecycle_kept_count) {
        char line[192] __attribute__((aligned(64)));
        char *head = lifecycle_kept[lifecycle_kept_first];
        int len = (int)strlen(head);
        memcpy(line, head, (size_t)len + 1);
        FSStatus wrote = FSWriteFile(&client, &lifecycle_cmd, line, 1, len, lifecycle_file, 0, FS_ERROR_FLAG_NONE);
        if (wrote != len) break;
        FSFlushFile(&client, &lifecycle_cmd, lifecycle_file, FS_ERROR_FLAG_NONE);
        lifecycle_kept_first = (lifecycle_kept_first + 1) % LIFECYCLE_KEPT;
        --lifecycle_kept_count;
    }
}
static void lifecycle_trace_open(void) {
    if (!logging_enabled || lifecycle_log_open) return;
    char path[256];
    char name[64]; snprintf(name, sizeof(name), "lifecycle-%llx.log", (unsigned long long)OSGetTime());
    app_path(path, sizeof(path), name);
    FSInitCmdBlock(&lifecycle_cmd);
    lifecycle_log_open = FSOpenFile(&client, &lifecycle_cmd, path, "w", &lifecycle_file, FS_ERROR_FLAG_NONE) == FS_STATUS_OK;
    lifecycle_checkpoint("trace v1 open; ProcUI shutdown deferred until cleanup");
    lifecycle_checkpoint("build " C2_BUILD_ID);
}
static void lifecycle_trace_close(void) {
    if (lifecycle_log_open) FSCloseFile(&client, &lifecycle_cmd, lifecycle_file, FS_ERROR_FLAG_NONE);
    lifecycle_log_open = 0;
}
/* Leave through the HOME path (ProcUI EXITING cleanup) from menu Quit. */
static void lifecycle_request_exit(void) {
    lifecycle_checkpoint("exit requested from the menu; taking the HOME exit path");
    lifecycle_exiting = 1;
    lifecycle_self_exit = 1;
}

/* exit.log: the tail of the process (after the session's SD files are closed)
 * on its own FS client, which stays valid until the SD card is unmounted.
 * Truncated by the first session of a run; later sessions append. */
#define LIFECYCLE_EXIT_WAIT_MS 10000
#define LIFECYCLE_HBL_TITLE_ID 0x0005000013374842ull
#define LIFECYCLE_MII_MAKER_JPN 0x000500101004A000ull
#define LIFECYCLE_MII_MAKER_USA 0x000500101004A100ull
#define LIFECYCLE_MII_MAKER_EUR 0x000500101004A200ull
static FSClient exit_client;
static FSCmdBlock exit_cmd;
static FSFileHandle exit_file;
static int exit_client_added, exit_log_is_open, exit_log_started;
static int exit_sd_mounted, exit_sd_added; /* released by lifecycle_final_exit */
/* Same decision as libwhb's WHBProcInit (its sFromHBL is private). */
static int lifecycle_from_hbl(void) {
    uint64_t id = OSGetTitleID();
    return id == LIFECYCLE_HBL_TITLE_ID || id == LIFECYCLE_MII_MAKER_JPN ||
           id == LIFECYCLE_MII_MAKER_USA || id == LIFECYCLE_MII_MAKER_EUR;
}
static void exit_log(const char *message) {
    OSReport("C2 exit: %s\n", message);
    if (!exit_log_is_open) return;
    char line[192] __attribute__((aligned(64)));
    int n = snprintf(line, sizeof(line), "%s\n", message);
    if (n <= 0 || n >= (int)sizeof(line)) return;
    FSStatus wrote = FSWriteFile(&exit_client, &exit_cmd, line, 1, n, exit_file, 0, FS_ERROR_FLAG_NONE);
    if (wrote == n) FSFlushFile(&exit_client, &exit_cmd, exit_file, FS_ERROR_FLAG_NONE);
}
static void exit_log_close(void) {
    if (exit_log_is_open) FSCloseFile(&exit_client, &exit_cmd, exit_file, FS_ERROR_FLAG_NONE);
    exit_log_is_open = 0;
    if (exit_client_added) FSDelClient(&exit_client, FS_ERROR_FLAG_NONE);
    exit_client_added = 0;
}
static void exit_log_open(void) {
    char path[256], line[96];
    if (exit_log_is_open) return;
    if (!exit_client_added && FSAddClient(&exit_client, FS_ERROR_FLAG_NONE) != FS_STATUS_OK) return;
    exit_client_added = 1;
    if (!logging_enabled) return;
    app_path(path, sizeof(path), "exit.log");
    FSInitCmdBlock(&exit_cmd);
    exit_log_is_open = FSOpenFile(&exit_client, &exit_cmd, path, exit_log_started ? "a" : "w", &exit_file, FS_ERROR_FLAG_NONE) == FS_STATUS_OK;
    exit_log_started = 1;
    snprintf(line, sizeof(line), "exit log v1; title %08x%08x from_hbl=%d",
             (unsigned)(OSGetTitleID() >> 32), (unsigned)OSGetTitleID(), lifecycle_from_hbl());
    exit_log(line);
}
/* End of a session: release the SD card now, or leave it to lifecycle_final_exit
 * when the process is leaving so the tail can still be logged. */
static void session_sd_release(int mounted, int added, int defer) {
    if (defer) { exit_sd_mounted = mounted; exit_sd_added = added; return; }
    exit_log_close();
    if (added && FSDelClient(&client, FS_ERROR_FLAG_ALL) != FS_STATUS_OK) OSReport("C2 lifecycle: FS client removal failed\n");
    if (mounted && !WHBUnmountSdCard()) OSReport("C2 lifecycle: SD unmount failed\n");
}
/* The last thing main does. With the home menu enabled (not from HBL) a Quit
 * chosen in the menu must go through ProcUI: SYSLaunchMenu, then keep polling
 * until EXITING (a bounded wait), before ProcUIShutdown. */
static void lifecycle_final_exit(void) {
    char line[96];
    int from_hbl = lifecycle_from_hbl();
    snprintf(line, sizeof(line), "tail: begin; self_exit=%d exit_received=%d from_hbl=%d",
             lifecycle_self_exit, lifecycle_exit_received, from_hbl);
    exit_log(line);
    if (exit_sd_added) {
        exit_log("tail: before FSDelClient");
        FSStatus r = FSDelClient(&client, FS_ERROR_FLAG_ALL);
        snprintf(line, sizeof(line), "tail: after FSDelClient (%d)", (int)r);
        exit_log(line);
    }
    exit_log("tail: before ProcUIClearCallbacks");
    ProcUIClearCallbacks();
    exit_log("tail: after ProcUIClearCallbacks");
    if (lifecycle_self_exit && !lifecycle_exit_received && !from_hbl) {
        exit_log("tail: before SYSLaunchMenu");
        SYSLaunchMenu();
        exit_log("tail: after SYSLaunchMenu; waiting for ProcUI EXITING");
        OSTime deadline = OSGetTime() + OSMillisecondsToTicks(LIFECYCLE_EXIT_WAIT_MS);
        ProcUIStatus last = (ProcUIStatus)-1;
        for (;;) {
            ProcUIStatus status = ProcUIProcessMessages(TRUE);
            if (status != last) {
                snprintf(line, sizeof(line), "tail: ProcUI status %d", (int)status);
                exit_log(line);
                last = status;
            }
            if (status == PROCUI_STATUS_EXITING) { lifecycle_exit_received = 1; break; }
            if (status == PROCUI_STATUS_RELEASE_FOREGROUND) {
                ProcUIDrawDoneRelease();
                exit_log("tail: acknowledged DrawDoneRelease");
                continue;
            }
            if (OSGetTime() >= deadline) { exit_log("tail: wait for EXITING timed out"); break; }
            OSSleepTicks(OSMillisecondsToTicks(16));
        }
    }
    exit_log("tail: before ProcUIShutdown");
    ProcUIShutdown();
    exit_log("tail: after ProcUIShutdown");
    if (exit_sd_mounted) {
        exit_log("tail: before SD unmount (last persisted line)");
        exit_log_close();
        BOOL unmounted = WHBUnmountSdCard();
        OSReport("C2 exit: SD unmount %s\n", unmounted ? "ok" : "failed");
    } else exit_log_close();
    OSReport("C2 exit: returning from main\n");
}
static int app_running(void) {
    if (lifecycle_exiting) return 0;
    for (;;) {
        ProcUIStatus status = ProcUIProcessMessages(TRUE);
        if (status == PROCUI_STATUS_EXITING) {
            lifecycle_checkpoint("ProcUI EXITING; returning to resource cleanup");
            lifecycle_exiting = 1;
            lifecycle_exit_received = 1;
            return 0;
        }
        if (status == PROCUI_STATUS_RELEASE_FOREGROUND) {
            lifecycle_checkpoint("foreground release: flushing profiler");
            performance_flush();
            if (lifecycle_sim && audio_initialized) {
                lifecycle_checkpoint("foreground release: stopping audio");
                audio_shutdown();
                lifecycle_suspended_audio = 1;
            }
            /* Hunt frames are submitted without waiting; finish the last one
             * before the GPU and the foreground buffers are released. */
            if (lifecycle_sim) GX2DrawDone();
            lifecycle_checkpoint("foreground release: acknowledging DrawDoneRelease");
            ProcUIDrawDoneRelease();
            // WHB's graphics release/acquire callbacks manage its foreground
            // buffers. Do not render or poll controllers until reacquired.
            continue;
        }
        if (status == PROCUI_STATUS_IN_BACKGROUND) {
            OSSleepTicks(OSMillisecondsToTicks(16));
            continue;
        }
        if (status == PROCUI_STATUS_IN_FOREGROUND) {
            if (lifecycle_suspended_audio && lifecycle_sim) {
                lifecycle_checkpoint("foreground reacquired: restoring audio");
                audio_resume(lifecycle_sim);
                lifecycle_suspended_audio = 0;
            }
            return !lifecycle_exiting;
        }
    }
}
