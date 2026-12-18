fn main() {
    #[cfg(feature = "dev-harness")]
    {
        // generate_context! requires path literals. Anchor the extra grant to
        // this crate regardless of the workspace used to invoke Cargo.
        let grant = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("dev-harness.json");
        println!("cargo:rerun-if-changed={}", grant.display());
        let out = std::path::PathBuf::from(std::env::var_os("OUT_DIR").unwrap());
        std::fs::write(
            out.join("harness-context.rs"),
            format!("tauri::generate_context!(capabilities = [{grant:?}])"),
        )
        .expect("dev-harness context");
    }
    // tauri-winres 0.3.7 canonicalizes paths then escapes apostrophes for RC.EXE,
    // which treats that escape literally. Copy only the public build icon to a
    // fresh temporary directory; gameplay data never enters this path.
    let temporary = std::env::temp_dir().join(format!("locallore-d01-icon-{}", std::process::id()));
    std::fs::create_dir(&temporary).expect("fresh icon build directory");
    let icon = temporary.join("icon.ico");
    std::fs::write(&icon, include_bytes!("icons/icon.ico")).expect("public icon copy");
    let result = tauri_build::try_build(
        tauri_build::Attributes::new()
            .windows_attributes(tauri_build::WindowsAttributes::new().window_icon_path(&icon))
            .app_manifest(tauri_build::AppManifest::new().commands(&[
                "host_call",
                "selected_story_preference",
                "player_preferences",
                "recover_creator_titles",
                "publish_creator_assignment",
                "episode_recaps",
                "episode_ending",
                "application_close",
                "author_context",
                "author_prepare_start",
                "author_commit_start",
                "author_lookup_start",
                "author_preview_discard",
                "harness_author_case",
                "harness_scene_oracle",
                "harness_v2_inspection_paging",
                "capture_preview",
                "capture_save",
                "capture_revoke",
                "harness_capture_case",
                "archive_catalog",
                "branch_retirement",
                "fork_start",
                "fork_lookup",
                "fork_boundaries",
                "memory_maintenance_start",
                "memory_inspection",
                "harness_memory_case",
                "harness_fork_case",
                "archive_export_preview",
                "archive_import_preview",
                "archive_export",
                "archive_import",
                "archive_status",
                "archive_cancel",
                "archive_discard",
                "harness_archive_case",
                "harness_archive_v3_fixture",
                "evaluation_catalog",
                "evaluation_curated",
                "evaluation_comparison",
                "evaluation_comparison_run",
                "evaluation_comparison_native",
                "evaluation_selected",
                "harness_selected_case",
                "harness_native_comparison_case",
                "harness_scene_model_guards",
                "harness_comparison_reader_case",
                "evaluation_start",
                "evaluation_open",
                "evaluation_status",
                "evaluation_read",
                "evaluation_cancel",
                "evaluation_resume",
                "evaluation_rerun",
                "harness_evaluation_case",
                "model_status",
                "model_import",
                "creator_portrait_pick",
                "creator_turn_voice",
                "creator_turn_interpret",
                "creator_named_parties",
                "portable_title_select",
                "portable_workshop_list",
                "portable_title_export",
                "portable_title_edition_key",
                "model_load",
                "set_hardware_acceleration",
                "retry_hardware_acceleration",
                "use_bundled_model",
                "dialogue_model_catalog",
                "install_dialogue_model",
                "import_dialogue_model",
                "select_dialogue_model",
                "remove_dialogue_model",
                "set_context_window",
                "model_unload",
                "model_cancel",
                "inspection_preview",
                "inspection_database_preview",
                "inspection_save",
                "inspection_cancel",
                "inspection_open",
                "inspection_storage",
                "inspection_load",
                "harness_export_case",
                "harness_model_case",
                "harness_checkpoint",
                "harness_viewport",
                "harness_finish",
                "harness_stats",
                "harness_oracle",
                "harness_reopen",
            ])),
    );
    std::fs::remove_file(&icon).expect("remove public icon copy");
    std::fs::remove_dir(&temporary).expect("remove empty build directory");
    result.expect("Tauri build");
}
