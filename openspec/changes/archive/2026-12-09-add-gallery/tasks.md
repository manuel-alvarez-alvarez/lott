# Tasks

Each group is one code task. Each code task ends with a program that works and with `just check` green.
Each code task writes one test for each scenario of its requirements, and cites the scenario as [spec-workflow.md](../../../../docs/spec-workflow.md) tells.
Each requirement of the delta spec is in one group only.
In the test tables, `(new)` marks a test that does not exist yet. Each test is in `crates/lott-tui/tests/it/gallery.rs`.
The tests draw the scenes in memory. Only the tests of the command run the example program, into a temporary directory.

## 1. Generator with the group start

Part `generator and start`.

- [x] 1.1 Add the module `gallery` to `lott-tui`: the scene list, the fixed content, the state of each scene and the file format. Build each state with the real model code, and draw it with `view_at_time`.
- [x] 1.2 Add the example program `gallery` and the recipe `just gallery`, with the options. Put `/gallery/current/` in `.gitignore`.
- [x] 1.3 Add the scenes of the group `start`.
- [x] 1.4 Add a section on the gallery to `docs/testing.md`.

Requirements:

- `gallery`: Approaches, Scene files, Format of a scene file, Frames in a row, Base settings, Fixed content of the scenes, Still frame of an animation, Parts that are not scenes, Gallery command, Options of the gallery command, Each scene draws, Mock approach, Scenes of the group start

| Scenario | Test |
| --- | --- |
| Approaches > Current approach is not in git | `the_current_approach_is_ignored_by_git` (new) |
| Scene files > One file for each scene | `the_command_writes_one_file_for_each_scene` (new) |
| Format of a scene file > Heading of a scene file | `the_heading_names_the_id_and_the_settings` (new) |
| Format of a scene file > Rows of a frame | `each_frame_row_is_one_line_of_the_full_width` (new) |
| Format of a scene file > Only SGR sequences | `a_scene_file_holds_only_sgr_sequences` (new) |
| Format of a scene file > Cells of the frame | `the_cells_of_the_file_are_the_cells_of_the_buffer` (new) |
| Frames in a row > Cat of two scenes | `two_scene_files_in_a_row_show_two_whole_frames` (new) |
| Base settings > Base heading | `each_base_scene_has_the_base_settings` (new) |
| Fixed content of the scenes > Same bytes at each run | `two_runs_write_the_same_bytes` (new) |
| Fixed content of the scenes > No terminal or environment | `the_environment_does_not_change_a_scene` (new) |
| Still frame of an animation > Spinner frame | `the_busy_turn_shows_the_first_spinner_frame` (new) |
| Parts that are not scenes > No hyperlink sequence | `a_link_shows_without_a_hyperlink_sequence` (new) |
| Gallery command > Run of the command | `the_command_removes_old_files_and_prints_the_count` (new) |
| Options of the gallery command > Full set in another setting | `the_options_change_the_full_set` (new) |
| Options of the gallery command > Variants keep their settings | `the_options_do_not_change_the_variants` (new) |
| Options of the gallery command > Value that is not valid | `a_value_that_is_not_valid_changes_no_file` (new) |
| Options of the gallery command > Values of the options | `the_command_accepts_each_value_of_the_table` (new) |
| Each scene draws > Scene table check | `each_scene_draws_its_text` (new) |
| Mock approach > Files of a mock approach | `each_mock_approach_has_each_base_scene` (new) |
| Scenes of the group start > Scene table of the group start | `each_start_scene_draws` (new) |

The test `each_scene_draws_its_text` checks the scenes that the code has. Each later task adds its scenes to the code, so the test then checks them too.
With no mock approach in the repository, `each_mock_approach_has_each_base_scene` checks no directory and passes.

## 2. Group transcript

Part `transcript`.

- [x] 2.1 Add the scenes of the group `transcript`.

Requirements:

- `gallery`: Scenes of the group transcript

| Scenario | Test |
| --- | --- |
| Scenes of the group transcript > Scene table of the group transcript | `each_transcript_scene_draws` (new) |

## 3. Group chrome

Part `chrome`.

- [x] 3.1 Add the scenes of the group `chrome`: the live area, the composer, the popups and the footer.

Requirements:

- `gallery`: Scenes of the group chrome

| Scenario | Test |
| --- | --- |
| Scenes of the group chrome > Scene table of the group chrome | `each_chrome_scene_draws` (new) |

## 4. Group dialogs

Part `dialogs`.

- [x] 4.1 Add the scenes of the group `dialogs`.

Requirements:

- `gallery`: Scenes of the group dialogs

| Scenario | Test |
| --- | --- |
| Scenes of the group dialogs > Scene table of the group dialogs | `each_dialog_scene_draws` (new) |

## 5. Group sheets

Part `sheets`.

- [x] 5.1 Add the scenes of the group `sheets`.

Requirements:

- `gallery`: Scenes of the group sheets

| Scenario | Test |
| --- | --- |
| Scenes of the group sheets > Scene table of the group sheets | `each_sheet_scene_draws` (new) |

## 6. Group variants and the archive

Part `variants`.

- [x] 6.1 Add the scenes of the group `variants` and the scene `variants-too-small`.
- [x] 6.2 Archive the change, as [spec-workflow.md](../../../../docs/spec-workflow.md#archive-the-change) tells.

Requirements:

- `gallery`: Scenes of the group variants

| Scenario | Test |
| --- | --- |
| Scenes of the group variants > Variant table | `each_variant_scene_draws_with_its_setting` (new) |
| Scenes of the group variants > Screen that is too small | `the_too_small_scene_has_one_line` (new) |
