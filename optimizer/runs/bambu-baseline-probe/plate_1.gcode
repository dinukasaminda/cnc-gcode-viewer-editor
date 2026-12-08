; HEADER_BLOCK_START
; BambuStudio 02.08.02.61
; model printing time: 12m 50s; total estimated time: 18m 48s
; total layer number: 100
; total filament length [mm] : 1231.06
; total filament volume [cm^3] : 2961.04
; total filament weight [g] : 3.73
; filament_density: 1.26
; filament_diameter: 1.75
; max_z_height: 20.00
; filament: 1
; support_material_on_wipe_tower: 0
; HEADER_BLOCK_END

; CONFIG_BLOCK_START
; accel_to_decel_enable = 0
; accel_to_decel_factor = 50%
; activate_air_filtration = 0
; additional_cooling_fan_speed = 70
; additional_fan_full_speed_layer = 0
; alternate_extra_wall = 0
; ams_filament_load_time_ams = 0
; ams_filament_load_time_ams_lite = 0
; ams_filament_load_time_n3f_s = 0
; ams_filament_unload_time_ams = 0
; ams_filament_unload_time_ams_lite = 0
; ams_filament_unload_time_n3f_s = 0
; apply_scarf_seam_on_circles = 1
; auxiliary_fan = 0
; avoid_crossing_wall_includes_support = 0
; bed_custom_model = 
; bed_custom_texture = 
; bed_exclude_area = 
; bed_heat_soak_area = 
; bed_temperature_formula = by_first_filament
; before_layer_change_gcode = 
; best_object_pos = 0.7,0.5
; bottom_color_penetration_layers = 3
; bottom_shell_layers = 3
; bottom_shell_thickness = 0
; bottom_surface_density = 100%
; bottom_surface_pattern = monotonic
; bridge_angle = 0
; bridge_flow = 1
; bridge_no_support = 0
; bridge_speed = 50
; brim_object_gap = 0.1
; brim_type = auto_brim
; brim_width = 5
; chamber_temperatures = 0
; change_filament_gcode = ;===== A1mini 20251031 =====\nG392 S0\nM1007 S0\nM620 S[next_extruder]A\nM204 S9000\nG1 Z{max_layer_z + 3.0} F1200\n\nM400\nM106 P1 S0\nM106 P2 S0\n{if old_filament_temp > 142 && next_extruder < 255}\nM104 S[old_filament_temp]\n{endif}\n\nG1 X180 F18000\n\n{if long_retractions_when_cut[previous_extruder]}\nM620.11 S1 I[previous_extruder] E-{retraction_distances_when_cut[previous_extruder]} F1200\n{else}\nM620.11 S0\n{endif}\nM400\n\nM620.1 E F{flush_volumetric_speeds[previous_extruder]/2.4053*60} T{flush_temperatures[previous_extruder]}\nM620.10 A0 F{flush_volumetric_speeds[previous_extruder]/2.4053*60}\nT[next_extruder]\nM620.1 E F{flush_volumetric_speeds[next_extruder]/2.4053*60} T{flush_temperatures[next_extruder]}\nM620.10 A1 F{flush_volumetric_speeds[next_extruder]/2.4053*60} L[flush_length] H[nozzle_diameter] T{flush_temperatures[next_extruder]}\n\nG1 Y90 F9000\n\n{if next_extruder < 255}\n\n{if long_retractions_when_cut[previous_extruder]}\nM620.11 S1 I[previous_extruder] E{retraction_distances_when_cut[previous_extruder]} F{flush_volumetric_speeds[previous_extruder]/2.4053*60}\nM628 S1\nG92 E0\nG1 E{retraction_distances_when_cut[previous_extruder]} F{flush_volumetric_speeds[previous_extruder]/2.4053*60}\nM400\nM629 S1\n{else}\nM620.11 S0\n{endif}\n\nM400\nG92 E0\nM628 S0\n\n{if flush_length_1 > 1}\n; FLUSH_START\n; always use highest temperature to flush\nM400\nM1002 set_filament_type:UNKNOWN\nM109 S[flush_temperatures[next_extruder]]\nM106 P1 S60\n{if flush_length_1 > 23.7}\nG1 E23.7 F{flush_volumetric_speeds[previous_extruder]/2.4053*60} ; do not need pulsatile flushing for start part\nG1 E{(flush_length_1 - 23.7) * 0.02} F50\nG1 E{(flush_length_1 - 23.7) * 0.23} F{flush_volumetric_speeds[previous_extruder]/2.4053*60}\nG1 E{(flush_length_1 - 23.7) * 0.02} F50\nG1 E{(flush_length_1 - 23.7) * 0.23} F{flush_volumetric_speeds[next_extruder]/2.4053*60}\nG1 E{(flush_length_1 - 23.7) * 0.02} F50\nG1 E{(flush_length_1 - 23.7) * 0.23} F{flush_volumetric_speeds[next_extruder]/2.4053*60}\nG1 E{(flush_length_1 - 23.7) * 0.02} F50\nG1 E{(flush_length_1 - 23.7) * 0.23} F{flush_volumetric_speeds[next_extruder]/2.4053*60}\n{else}\nG1 E{flush_length_1} F{flush_volumetric_speeds[previous_extruder]/2.4053*60}\n{endif}\n; FLUSH_END\nG1 E-[old_retract_length_toolchange] F1800\nG1 E[old_retract_length_toolchange] F300\nM400\nM1002 set_filament_type:{filament_type[next_extruder]}\n{endif}\n\n{if flush_length_1 > 45 && flush_length_2 > 1}\n; WIPE\nM400\nM106 P1 S178\nM400 S3\nG1 X-3.5 F18000\nG1 X-13.5 F3000\nG1 X-3.5 F18000\nG1 X-13.5 F3000\nG1 X-3.5 F18000\nG1 X-13.5 F3000\nM400\nM106 P1 S0\n{endif}\n\n{if flush_length_2 > 1}\nM106 P1 S60\n; FLUSH_START\nG1 E{flush_length_2 * 0.18} F{flush_volumetric_speeds[next_extruder]/2.4053*60}\nG1 E{flush_length_2 * 0.02} F50\nG1 E{flush_length_2 * 0.18} F{flush_volumetric_speeds[next_extruder]/2.4053*60}\nG1 E{flush_length_2 * 0.02} F50\nG1 E{flush_length_2 * 0.18} F{flush_volumetric_speeds[next_extruder]/2.4053*60}\nG1 E{flush_length_2 * 0.02} F50\nG1 E{flush_length_2 * 0.18} F{flush_volumetric_speeds[next_extruder]/2.4053*60}\nG1 E{flush_length_2 * 0.02} F50\nG1 E{flush_length_2 * 0.18} F{flush_volumetric_speeds[next_extruder]/2.4053*60}\nG1 E{flush_length_2 * 0.02} F50\n; FLUSH_END\nG1 E-[new_retract_length_toolchange] F1800\nG1 E[new_retract_length_toolchange] F300\n{endif}\n\n{if flush_length_2 > 45 && flush_length_3 > 1}\n; WIPE\nM400\nM106 P1 S178\nM400 S3\nG1 X-3.5 F18000\nG1 X-13.5 F3000\nG1 X-3.5 F18000\nG1 X-13.5 F3000\nG1 X-3.5 F18000\nG1 X-13.5 F3000\nM400\nM106 P1 S0\n{endif}\n\n{if flush_length_3 > 1}\nM106 P1 S60\n; FLUSH_START\nG1 E{flush_length_3 * 0.18} F{flush_volumetric_speeds[next_extruder]/2.4053*60}\nG1 E{flush_length_3 * 0.02} F50\nG1 E{flush_length_3 * 0.18} F{flush_volumetric_speeds[next_extruder]/2.4053*60}\nG1 E{flush_length_3 * 0.02} F50\nG1 E{flush_length_3 * 0.18} F{flush_volumetric_speeds[next_extruder]/2.4053*60}\nG1 E{flush_length_3 * 0.02} F50\nG1 E{flush_length_3 * 0.18} F{flush_volumetric_speeds[next_extruder]/2.4053*60}\nG1 E{flush_length_3 * 0.02} F50\nG1 E{flush_length_3 * 0.18} F{flush_volumetric_speeds[next_extruder]/2.4053*60}\nG1 E{flush_length_3 * 0.02} F50\n; FLUSH_END\nG1 E-[new_retract_length_toolchange] F1800\nG1 E[new_retract_length_toolchange] F300\n{endif}\n\n{if flush_length_3 > 45 && flush_length_4 > 1}\n; WIPE\nM400\nM106 P1 S178\nM400 S3\nG1 X-3.5 F18000\nG1 X-13.5 F3000\nG1 X-3.5 F18000\nG1 X-13.5 F3000\nG1 X-3.5 F18000\nG1 X-13.5 F3000\nM400\nM106 P1 S0\n{endif}\n\n{if flush_length_4 > 1}\nM106 P1 S60\n; FLUSH_START\nG1 E{flush_length_4 * 0.18} F{flush_volumetric_speeds[next_extruder]/2.4053*60}\nG1 E{flush_length_4 * 0.02} F50\nG1 E{flush_length_4 * 0.18} F{flush_volumetric_speeds[next_extruder]/2.4053*60}\nG1 E{flush_length_4 * 0.02} F50\nG1 E{flush_length_4 * 0.18} F{flush_volumetric_speeds[next_extruder]/2.4053*60}\nG1 E{flush_length_4 * 0.02} F50\nG1 E{flush_length_4 * 0.18} F{flush_volumetric_speeds[next_extruder]/2.4053*60}\nG1 E{flush_length_4 * 0.02} F50\nG1 E{flush_length_4 * 0.18} F{flush_volumetric_speeds[next_extruder]/2.4053*60}\nG1 E{flush_length_4 * 0.02} F50\n; FLUSH_END\n{endif}\n\nM629\n\nM400\nM106 P1 S60\nM109 S[new_filament_temp]\nG1 E5 F{flush_volumetric_speeds[next_extruder]/2.4053*60} ;Compensate for filament spillage during waiting temperature\nM400\nG92 E0\nG1 E-[new_retract_length_toolchange] F1800\nM400\nM106 P1 S178\nM400 S3\nG1 X-3.5 F18000\nG1 X-13.5 F3000\nG1 X-3.5 F18000\nG1 X-13.5 F3000\nG1 X-3.5 F18000\nG1 X-13.5 F3000\nG1 X-3.5 F18000\nG1 X-13.5 F3000\nM400\nG1 Z{max_layer_z + 3.0} F3000\nM106 P1 S0\n{if layer_z <= (initial_layer_print_height + 0.001)}\nM204 S[initial_layer_acceleration]\n{else}\nM204 S[default_acceleration]\n{endif}\n{else}\nG1 X[x_after_toolchange] Y[y_after_toolchange] Z[z_after_toolchange] F12000\n{endif}\n\nM622.1 S0\nM9833 F{outer_wall_volumetric_speed/2.4} A0.3 ; cali dynamic extrusion compensation\nM1002 judge_flag filament_need_cali_flag\nM622 J1\n  G92 E0\n  G1 E-[new_retract_length_toolchange] F1800\n  M400\n  \n  M106 P1 S178\n  M400 S7\n  G1 X0 F18000\n  G1 X-13.5 F3000\n  G1 X0 F18000 ;wipe and shake\n  G1 X-13.5 F3000\n  G1 X0 F12000 ;wipe and shake\n  G1 X-13.5 F3000\n  G1 X0 F12000 ;wipe and shake\n  M400\n  M106 P1 S0 \nM623\n\nM621 S[next_extruder]A\nG392 S0\n\nM1007 S1\n
; circle_compensation_manual_offset = 0
; circle_compensation_speed = 200
; close_additional_fan_first_x_layers = 1
; close_fan_the_first_x_layers = 1
; compatible_printers_condition = 
; complete_print_exhaust_fan_speed = 70
; cool_plate_temp = 35
; cool_plate_temp_initial_layer = 35
; cooling_filter_enabled = 0
; cooling_perimeter_transition_distance = 10
; cooling_slowdown_logic = uniform_cooling
; counter_coef_1 = 0
; counter_coef_2 = 0.008
; counter_coef_3 = -0.041
; counter_limit_max = 0.033
; counter_limit_min = -0.035
; counterbore_hole_bridging = none
; curr_bed_type = Textured PEI Plate
; default_acceleration = 6000
; default_ams_type = -1
; default_filament_colour = ""
; default_filament_profile = "Bambu PLA Basic @BBL A1M"
; default_jerk = 0
; default_nozzle_volume_type = Standard
; default_print_profile = 0.20mm Standard @BBL A1M
; deretraction_speed = 30
; detect_floating_vertical_shell = 1
; detect_narrow_internal_solid_infill = 1
; detect_overhang_wall = 1
; detect_thin_wall = 0
; diameter_limit = 50
; different_settings_to_system = ;;
; draft_shield = disabled
; during_print_exhaust_fan_speed = 70
; elefant_foot_compensation = 0
; embedding_wall_into_infill = 0
; enable_arc_fitting = 1
; enable_circle_compensation = 0
; enable_filament_dynamic_map = 0
; enable_height_slowdown = 0
; enable_long_retraction_when_cut = 2
; enable_mixed_color_sublayer = 0
; enable_order_independent_overlap_carving = 0
; enable_overhang_bridge_fan = 1
; enable_overhang_speed = 1
; enable_pre_heating = 0
; enable_pressure_advance = 0
; enable_prime_tower = 1
; enable_support = 0
; enable_support_ironing = 0
; enable_tower_interface_features = 0
; enable_wrapping_detection = 0
; enforce_support_layers = 0
; eng_plate_temp = 0
; eng_plate_temp_initial_layer = 0
; ensure_vertical_shell_thickness = enabled
; exclude_object = 1
; extruder_ams_count = 
; extruder_clearance_dist_to_rod = 56.5
; extruder_clearance_height_to_lid = 180
; extruder_clearance_height_to_rod = 25
; extruder_clearance_max_radius = 73
; extruder_colour = #018001
; extruder_max_nozzle_count = 1
; extruder_nozzle_stats = 
; extruder_offset = 0x0
; extruder_printable_area = 
; extruder_type = Direct Drive
; extruder_variant_list = "Direct Drive Standard"
; fan_cooling_layer_time = 80
; fan_direction = undefine
; fan_max_speed = 80
; fan_min_speed = 60
; farthest_point_timelapse = 0
; filament_adaptive_volumetric_speed = 0
; filament_adhesiveness_category = 100
; filament_bridge_speed = 25
; filament_change_length = 5
; filament_change_length_nc = 10
; filament_colour = #00AE42
; filament_cooling_before_tower = 0
; filament_cost = 19.99
; filament_density = 1.26
; filament_dev_ams_drying_ams_limitations = 1
; filament_dev_ams_drying_heat_distortion_temperature = 45
; filament_dev_ams_drying_temperature = 45
; filament_dev_ams_drying_time = 12
; filament_dev_chamber_drying_bed_temperature = 70
; filament_dev_chamber_drying_time = 12
; filament_dev_drying_cooling_temperature = 45
; filament_dev_drying_softening_temperature = 50
; filament_diameter = 1.75
; filament_enable_overhang_speed = 1
; filament_end_gcode = "; filament end gcode \n\n"
; filament_extruder_compatibility = 0
; filament_extruder_variant = "Direct Drive Standard"
; filament_flow_ratio = 0.98
; filament_flush_temp = 0
; filament_flush_temp_fast = 0
; filament_flush_volumetric_speed = 0
; filament_ids = GFA00
; filament_is_mixed = 0
; filament_is_support = 0
; filament_long_retractions_when_cut = 1
; filament_map = 1
; filament_map_2 = 0
; filament_map_mode = Auto For Flush
; filament_max_volumetric_speed = 21
; filament_metal_stickiness = None
; filament_minimal_purge_on_wipe_tower = 15
; filament_mixed_components = ""
; filament_mixed_gradient = 0
; filament_mixed_gradient_curve = ""
; filament_mixed_gradient_per_part = 0
; filament_mixed_gradient_range = ""
; filament_mixed_sublayer_ratios = ""
; filament_notes = 
; filament_nozzle_map = 0
; filament_overhang_1_4_speed = 0
; filament_overhang_2_4_speed = 50
; filament_overhang_3_4_speed = 30
; filament_overhang_4_4_speed = 10
; filament_overhang_totally_speed = 10
; filament_pre_cooling_temperature = 0
; filament_pre_cooling_temperature_nc = 0
; filament_preheat_temperature_delta = 0
; filament_prime_volume = 30
; filament_prime_volume_nc = 60
; filament_printable = 3
; filament_ramming_travel_time = 0
; filament_ramming_travel_time_nc = 0
; filament_ramming_volumetric_speed = -1
; filament_ramming_volumetric_speed_nc = -1
; filament_retract_length_nc = 14
; filament_retraction_distances_when_cut = 18
; filament_scarf_gap = 0%
; filament_scarf_height = 10%
; filament_scarf_length = 10
; filament_scarf_seam_type = none
; filament_self_index = 1
; filament_settings_id = "Bambu PLA Basic @BBL A1M"
; filament_shrink = 100%
; filament_soluble = 0
; filament_start_gcode = "; filament start gcode\n{if  (bed_temperature[current_extruder] >55)||(bed_temperature_initial_layer[current_extruder] >55)}M106 P3 S200\n{elsif(bed_temperature[current_extruder] >50)||(bed_temperature_initial_layer[current_extruder] >50)}M106 P3 S150\n{elsif(bed_temperature[current_extruder] >45)||(bed_temperature_initial_layer[current_extruder] >45)}M106 P3 S50\n{endif}\n\n{if activate_air_filtration[current_extruder] && support_air_filtration}\nM106 P3 S{during_print_exhaust_fan_speed_num[current_extruder]} \n{endif}"
; filament_tower_interface_pre_extrusion_dist = 10
; filament_tower_interface_pre_extrusion_length = 0
; filament_tower_interface_print_temp = -1
; filament_tower_interface_purge_volume = 20
; filament_tower_ironing_area = 4
; filament_type = PLA
; filament_velocity_adaptation_factor = 1
; filament_vendor = "Bambu Lab"
; filament_volume_map = 0
; filename_format = {input_filename_base}_{filament_type[0]}_{print_time}.gcode
; fill_multiline = 1
; filter_out_gap_fill = 0
; first_layer_print_sequence = 0
; first_x_layer_fan_speed = 0
; first_x_layer_part_fan_speed = 0
; flush_into_infill = 0
; flush_into_objects = 0
; flush_into_support = 1
; flush_multiplier = 1
; flush_multiplier_fast = 1.2
; flush_volumes_matrix = 0,280,280,280,280,0,280,280,280,280,0,280,280,280,280,0
; flush_volumes_vector = 140,140,140,140,140,140,140,140
; full_fan_speed_layer = 0
; fuzzy_skin = none
; fuzzy_skin_first_layer = 0
; fuzzy_skin_mode = displacement
; fuzzy_skin_noise_type = classic
; fuzzy_skin_octaves = 4
; fuzzy_skin_persistence = 0.5
; fuzzy_skin_point_distance = 0.8
; fuzzy_skin_scale = 1
; fuzzy_skin_thickness = 0.3
; gap_infill_speed = 250
; gcode_add_line_number = 0
; gcode_flavor = marlin
; grab_length = 17.4
; group_algo_with_time = 0
; has_filament_switcher = 0
; has_scarf_joint_seam = 0
; head_wrap_detect_zone = 156x152,180x152,180x180,156x180
; hole_coef_1 = 0
; hole_coef_2 = -0.008
; hole_coef_3 = 0.23415
; hole_limit_max = 0.22
; hole_limit_min = 0.088
; hot_plate_temp = 60
; hot_plate_temp_initial_layer = 60
; hotend_cooling_rate = 2
; hotend_heating_rate = 2
; impact_strength_z = 13.8
; independent_support_layer_height = 1
; infill_combination = 0
; infill_direction = 45
; infill_instead_top_bottom_surfaces = 0
; infill_jerk = 9
; infill_lock_depth = 1
; infill_rotate_step = 0
; infill_shift_step = 0.4
; infill_wall_overlap = 15%
; inherits_group = ;;
; initial_layer_acceleration = 500
; initial_layer_flow_ratio = 1
; initial_layer_infill_speed = 105
; initial_layer_jerk = 9
; initial_layer_line_width = 0.5
; initial_layer_print_height = 0.2
; initial_layer_speed = 50
; initial_layer_travel_acceleration = 6000
; inner_wall_acceleration = 0
; inner_wall_jerk = 9
; inner_wall_line_width = 0.45
; inner_wall_speed = 300
; interface_shells = 0
; interlocking_beam = 0
; interlocking_beam_layer_count = 2
; interlocking_beam_width = 0.8
; interlocking_boundary_avoidance = 2
; interlocking_depth = 2
; interlocking_orientation = 22.5
; internal_bridge_support_thickness = 0.8
; internal_solid_infill_line_width = 0.42
; internal_solid_infill_pattern = zig-zag
; internal_solid_infill_speed = 250
; ironing_direction = 45
; ironing_fan_speed = -1
; ironing_flow = 10%
; ironing_inset = 0.21
; ironing_pattern = zig-zag
; ironing_spacing = 0.15
; ironing_speed = 30
; ironing_type = no ironing
; is_infill_first = 0
; layer_change_gcode = ; layer num/total_layer_count: {layer_num+1}/[total_layer_count]\n; update layer progress\nM73 L{layer_num+1}\nM991 S0 P{layer_num} ;notify layer change
; layer_height = 0.2
; line_width = 0.42
; locked_skeleton_infill_pattern = zigzag
; locked_skin_infill_pattern = crosszag
; long_retractions_when_cut = 0
; long_retractions_when_ec = 0
; machine_bed_mass_Y = 0
; machine_end_gcode = ;===== date: 20260513 =====================\n;turn off nozzle clog detect\nG392 S0\n\nM400 ; wait for buffer to clear\nG92 E0 ; zero the extruder\nG90\nG1 Z{max_layer_z + 0.4} F900 ; lower z a little\nG1 X0 Y{first_layer_center_no_wipe_tower[1]} F18000 ; move to safe pos\nG1 X-13.0 F3000 ; move to safe pos\n{if !spiral_mode && print_sequence != \"by object\"}\nM1002 judge_flag timelapse_record_flag\nM622 J1\nM400 P100\nM971 S11 C11 O0\nM400 P100\nM971 S11 C11 O0\nM400 P100\nM971 S11 C11 O0\nM400 P100\nM971 S11 C11 O0\nM400 P100\nM971 S11 C11 O0\nM400 P100\nM971 S11 C11 O0\nM400 P100\nM971 S11 C11 O0\nM400 P100\nM971 S11 C11 O0\nM400 P100\nM971 S11 C11 O0\nM400 P100\nM971 S11 C11 O0\nM400 P100\nM971 S11 C11 O0\nM400 P100\nM971 S11 C11 O0\nM400 P100\nM971 S11 C11 O0\nM400 P100\nM971 S11 C11 O0\nM400 P100\nM971 S11 C11 O0\nM400 P100\nM971 S11 C11 O0\nM400 P100\nM971 S11 C11 O0\nM400 P100\nM971 S11 C11 O0\nM400 P100\nM971 S11 C11 O0\nM400 P100\nM971 S11 C11 O0\nM400 P100\nM971 S11 C11 O0\nM400 P100\nM971 S11 C11 O0\nM400 P100\nM971 S11 C11 O0\nM400 P100\nM971 S11 C11 O0\nM400 P100\nM971 S11 C11 O0\nM400 P100\nM971 S11 C11 O0\nM400 P100\nM971 S11 C11 O0\nM400 P100\nM971 S11 C11 O0\nM400 P100\nM971 S11 C11 O0\nM400 P100\nM971 S11 C11 O0\nM991 S0 P-1 ;end timelapse at safe pos\nM623\n{endif}\n\nM140 S0 ; turn off bed\nM106 S0 ; turn off fan\nM106 P2 S0 ; turn off remote part cooling fan\nM106 P3 S0 ; turn off chamber cooling fan\n\n;G1 X27 F15000 ; wipe\n\n; pull back filament to AMS\nM620 S255\nG1 X181 F12000\nT255\nG1 X0 F18000\nG1 X-13.0 F3000\nG1 X0 F18000 ; wipe\nM621 S255\n\nM104 S0 ; turn off hotend\n\nM400 ; wait all motion done\nM17 S\nM17 Z0.4 ; lower z motor current to reduce impact if there is something in the bottom\n{if (max_layer_z + 100.0) < 180}\n    G1 Z{max_layer_z + 100.0} F600\n    G1 Z{max_layer_z +98.0}\n{else}\n    G1 Z180 F600\n    G1 Z180\n{endif}\nM400 P100\nM17 R ; restore z current\n\nG90\nG1 X-13 Y180 F3600\n\nG91\nG1 Z-1 F600\nG90\nM83\n\nM220 S100  ; Reset feedrate magnitude\nM201.2 K1.0 ; Reset acc magnitude\nM73.2   R1.0 ;Reset left time magnitude\nM1002 set_gcode_claim_speed_level : 0\n\n;=====printer finish  sound=========\nM17\nM400 S1\nM1006 S1\nM1006 A0 B20 L100 C37 D20 M100 E42 F20 N100\nM1006 A0 B10 L100 C44 D10 M100 E44 F10 N100\nM1006 A0 B10 L100 C46 D10 M100 E46 F10 N100\nM1006 A44 B20 L100 C39 D20 M100 E48 F20 N100\nM1006 A0 B10 L100 C44 D10 M100 E44 F10 N100\nM1006 A0 B10 L100 C0 D10 M100 E0 F10 N100\nM1006 A0 B10 L100 C39 D10 M100 E39 F10 N100\nM1006 A0 B10 L100 C0 D10 M100 E0 F10 N100\nM1006 A0 B10 L100 C44 D10 M100 E44 F10 N100\nM1006 A0 B10 L100 C0 D10 M100 E0 F10 N100\nM1006 A0 B10 L100 C39 D10 M100 E39 F10 N100\nM1006 A0 B10 L100 C0 D10 M100 E0 F10 N100\nM1006 A44 B10 L100 C0 D10 M100 E48 F10 N100\nM1006 A0 B10 L100 C0 D10 M100 E0 F10 N100\nM1006 A44 B20 L100 C41 D20 M100 E49 F20 N100\nM1006 A0 B20 L100 C0 D20 M100 E0 F20 N100\nM1006 A0 B20 L100 C37 D20 M100 E37 F20 N100\nM1006 W\n;=====printer finish  sound=========\nM400 S1\nM18 X Y Z\n
; machine_hotend_change_time = 0
; machine_load_filament_time = 28
; machine_max_acceleration_e = 5000,5000
; machine_max_acceleration_extruding = 20000,20000
; machine_max_acceleration_retracting = 5000,5000
; machine_max_acceleration_travel = 6000,6000
; machine_max_acceleration_x = 6000,6000
; machine_max_acceleration_y = 6000,6000
; machine_max_acceleration_z = 1500,1500
; machine_max_force_Y = 0
; machine_max_jerk_e = 3,3
; machine_max_jerk_x = 9,9
; machine_max_jerk_y = 9,9
; machine_max_jerk_z = 5,5
; machine_max_printed_mass = 0
; machine_max_speed_e = 30,30
; machine_max_speed_x = 500,200
; machine_max_speed_y = 500,200
; machine_max_speed_z = 30,30
; machine_min_extruding_rate = 0,0
; machine_min_travel_rate = 0,0
; machine_pause_gcode = M400 U1
; machine_prepare_compensation_time = 260
; machine_start_gcode = ;===== machine: A1 mini =========================\n;===== date: 20260513 ==================\n\n;===== start to heat heatbead&hotend==========\nM1002 gcode_claim_action : 2\nM1002 set_filament_type:{filament_type[initial_no_support_extruder]}\nM104 S170\nM140 S[bed_temperature_initial_layer_single]\nG392 S0 ;turn off clog detect\nM9833.2\n;=====start printer sound ===================\nM17\nM400 S1\nM1006 S1\nM1006 A0 B0 L100 C37 D10 M100 E37 F10 N100\nM1006 A0 B0 L100 C41 D10 M100 E41 F10 N100\nM1006 A0 B0 L100 C44 D10 M100 E44 F10 N100\nM1006 A0 B10 L100 C0 D10 M100 E0 F10 N100\nM1006 A43 B10 L100 C39 D10 M100 E46 F10 N100\nM1006 A0 B0 L100 C0 D10 M100 E0 F10 N100\nM1006 A0 B0 L100 C39 D10 M100 E43 F10 N100\nM1006 A0 B0 L100 C0 D10 M100 E0 F10 N100\nM1006 A0 B0 L100 C41 D10 M100 E41 F10 N100\nM1006 A0 B0 L100 C44 D10 M100 E44 F10 N100\nM1006 A0 B0 L100 C49 D10 M100 E49 F10 N100\nM1006 A0 B0 L100 C0 D10 M100 E0 F10 N100\nM1006 A44 B10 L100 C39 D10 M100 E48 F10 N100\nM1006 A0 B0 L100 C0 D10 M100 E0 F10 N100\nM1006 A0 B0 L100 C39 D10 M100 E44 F10 N100\nM1006 A0 B0 L100 C0 D10 M100 E0 F10 N100\nM1006 A43 B10 L100 C39 D10 M100 E46 F10 N100\nM1006 W\nM18\n;=====avoid end stop =================\nG91\nG380 S2 Z30 F1200\nG380 S3 Z-20 F1200\nG1 Z5 F1200\nG90\n\n;===== reset machine status =================\nM204 S6000\n\nM630 S0 P0\nG91\nM17 Z0.3 ; lower the z-motor current\n\nG90\nM17 X0.7 Y0.9 Z0.5 ; reset motor current to default\nM960 S5 P1 ; turn on logo lamp\nG90\nM83\nM220 S100 ;Reset Feedrate\nM221 S100 ;Reset Flowrate\nM73.2   R1.0 ;Reset left time magnitude\n;====== cog noise reduction=================\nM982.2 S1 ; turn on cog noise reduction\n\n;===== prepare print temperature and material ==========\nM400\nM18\nM109 S100 H170\nM104 S170\nM400\nM17\nM400\nG28 X\n\nM211 X0 Y0 Z0 ;turn off soft endstop ; turn off soft endstop to prevent protential logic problem\n\nM975 S1 ; turn on\n\nG1 X0.0 F30000\nG1 X-13.5 F3000\n\nM620 M ;enable remap\nM620 S[initial_no_support_extruder]A   ; switch material if AMS exist\n    G392 S0 ;turn on clog detect\n    M1002 gcode_claim_action : 4\n    M400\n    M1002 set_filament_type:UNKNOWN\n    M109 S[nozzle_temperature_initial_layer]\n{if (filament_type[initial_no_support_extruder] == \"PLA\") && (nozzle_diameter != 0.2)}\n    M104 S220\n{else}\n    M104 S250\n{endif}\n    M400\n    T[initial_no_support_extruder]\n    G1 X-13.5 F3000\n    M400\n{if (filament_type[initial_no_support_extruder] == \"PLA\") && (nozzle_diameter != 0.2)}\n    M620.1 E F{flush_volumetric_speeds[initial_no_support_extruder]/2.4053*60} T220\n    M109 S220 ;set nozzle to common flush temp\n{else}\n    M620.1 E F{flush_volumetric_speeds[initial_no_support_extruder]/2.4053*60} T{flush_temperatures[initial_no_support_extruder]}\n    M109 S250 ;set nozzle to common flush temp\n{endif}\n    M106 P1 S0\n    G92 E0\n    G1 E50 F200\n    M400\n    M1002 set_filament_type:{filament_type[initial_no_support_extruder]}\n{if (filament_type[initial_no_support_extruder] == \"PLA\") && (nozzle_diameter != 0.2)}\n    M104 S220\n{else}\n    M104 S{flush_temperatures[initial_no_support_extruder]}\n{endif}\n    G92 E0\n    G1 E50 F{flush_volumetric_speeds[initial_no_support_extruder]/2.4053*60}\n    M400\n    M106 P1 S178\n    G92 E0\n    G1 E5 F{flush_volumetric_speeds[initial_no_support_extruder]/2.4053*60}\n    M109 S{nozzle_temperature_initial_layer[initial_no_support_extruder]-20} ; drop nozzle temp, make filament shink a bit\n    M104 S{nozzle_temperature_initial_layer[initial_no_support_extruder]-40}\n    G92 E0\n    G1 E-0.5 F300\n\n    G1 X0 F30000\n    G1 X-13.5 F3000\n    G1 X0 F30000 ;wipe and shake\n    G1 X-13.5 F3000\n    G1 X0 F12000 ;wipe and shake\n    G1 X0 F30000\n    G1 X-13.5 F3000\n    M109 S{nozzle_temperature_initial_layer[initial_no_support_extruder]-40}\n    G392 S0 ;turn off clog detect\nM621 S[initial_no_support_extruder]A\n\nM400\nM106 P1 S0\n;===== prepare print temperature and material end =====\n\n\n;===== mech mode fast check============================\nM1002 gcode_claim_action : 3\nG0 X25 Y175 F20000 ; find a soft place to home\n;M104 S0\nG28 Z P0 T300; home z with low precision,permit 300deg temperature\nG29.2 S0 ; turn off ABL\nM104 S170\n\n; build plate detect\nM1002 judge_flag build_plate_detect_flag\nM622 S1\n  G39.4\n  M400\nM623\n\nG1 Z5 F3000\nG1 X90 Y-1 F30000\nM400 P200\nM970.3 Q1 A7 K0 O2\nM974 Q1 S2 P0\n\nG1 X90 Y0 Z5 F30000\nM400 P200\nM970 Q0 A10 B50 C90 H15 K0 M20 O3\nM974 Q0 S2 P0\n\nM975 S1\nG1 F30000\nG1 X-1 Y10\nG28 X ; re-home XY\n\n;===== wipe nozzle ===============================\nM1002 gcode_claim_action : 14\nM975 S1\n\nM104 S170 ; set temp down to heatbed acceptable\nM106 S255 ; turn on fan (G28 has turn off fan)\nM211 S; push soft endstop status\nM211 X0 Y0 Z0 ;turn off Z axis endstop\n\nM83\nG1 E-1 F500\nG90\nM83\n\nM109 S170\nM104 S140\nG0 X90 Y-4 F30000\nG380 S3 Z-5 F1200\nG1 Z2 F1200\nG1 X91 F10000\nG380 S3 Z-5 F1200\nG1 Z2 F1200\nG1 X92 F10000\nG380 S3 Z-5 F1200\nG1 Z2 F1200\nG1 X93 F10000\nG380 S3 Z-5 F1200\nG1 Z2 F1200\nG1 X94 F10000\nG380 S3 Z-5 F1200\nG1 Z2 F1200\nG1 X95 F10000\nG380 S3 Z-5 F1200\nG1 Z2 F1200\nG1 X96 F10000\nG380 S3 Z-5 F1200\nG1 Z2 F1200\nG1 X97 F10000\nG380 S3 Z-5 F1200\nG1 Z2 F1200\nG1 X98 F10000\nG380 S3 Z-5 F1200\nG1 Z2 F1200\nG1 X99 F10000\nG380 S3 Z-5 F1200\nG1 Z2 F1200\nG1 X99 F10000\nG380 S3 Z-5 F1200\nG1 Z2 F1200\nG1 X99 F10000\nG380 S3 Z-5 F1200\nG1 Z2 F1200\nG1 X99 F10000\nG380 S3 Z-5 F1200\nG1 Z2 F1200\nG1 X99 F10000\nG380 S3 Z-5 F1200\n\nG1 Z5 F30000\n;;;;;;;;;;;;;;;;;;;;;;;;;;;;;;\nG1 X25 Y175 F30000.1 ;Brush material\nG1 Z0.2 F30000.1\nG1 Y185\nG91\nG1 X-30 F30000\nG1 Y-2\nG1 X27\nG1 Y1.5\nG1 X-28\nG1 Y-2\nG1 X30\nG1 Y1.5\nG1 X-30\nG90\nM83\n\nG1 Z5 F3000\nG0 X50 Y175 F20000 ; find a soft place to home\nG28 Z P0 T300; home z with low precision, permit 300deg temperature\nG29.2 S0 ; turn off ABL\n\nG0 X85 Y185 F10000 ;move to exposed steel surface and stop the nozzle\nG0 Z-1.01 F10000\nG91\n\nG2 I1 J0 X2 Y0 F2000.1\nG2 I-0.75 J0 X-1.5\nG2 I1 J0 X2\nG2 I-0.75 J0 X-1.5\nG2 I1 J0 X2\nG2 I-0.75 J0 X-1.5\nG2 I1 J0 X2\nG2 I-0.75 J0 X-1.5\nG2 I1 J0 X2\nG2 I-0.75 J0 X-1.5\nG2 I1 J0 X2\nG2 I-0.75 J0 X-1.5\nG2 I1 J0 X2\nG2 I-0.75 J0 X-1.5\nG2 I1 J0 X2\nG2 I-0.75 J0 X-1.5\nG2 I1 J0 X2\nG2 I-0.75 J0 X-1.5\nG2 I1 J0 X2\nG2 I-0.75 J0 X-1.5\n\nG90\nG1 Z5 F30000\nG1 X25 Y175 F30000.1 ;Brush material\nG1 Z0.2 F30000.1\nG1 Y185\nG91\nG1 X-30 F30000\nG1 Y-2\nG1 X27\nG1 Y1.5\nG1 X-28\nG1 Y-2\nG1 X30\nG1 Y1.5\nG1 X-30\nG90\nM83\n\nG1 Z5\nG0 X55 Y175 F20000 ; find a soft place to home\nG28 Z P0 T300; home z with low precision, permit 300deg temperature\nG29.2 S0 ; turn off ABL\n\nG1 Z10\nG1 X85 Y185\nG1 Z-1.01\nG1 X95\nG1 X90\n\nM211 R; pop softend status\n\nM106 S0 ; turn off fan , too noisy\n;===== wipe nozzle end ================================\n\n\n;===== wait heatbed  ====================\nM1002 gcode_claim_action:54\nM104 S0\nM190 S[bed_temperature_initial_layer_single];set bed temp\nM109 S140\n\nG1 Z5 F3000\nG29.2 S1\nG1 X10 Y10 F20000\n\n;===== bed leveling ==================================\n;M1002 set_flag g29_before_print_flag=1\nM1002 judge_flag g29_before_print_flag\nM622 J1\n    M1002 gcode_claim_action : 1\n    G29 A1 X{first_layer_print_min[0]} Y{first_layer_print_min[1]} I{first_layer_print_size[0]} J{first_layer_print_size[1]}\n    M400\n    M500 ; save cali data\nM623\n;===== bed leveling end ================================\n\n;===== home after wipe mouth============================\nM1002 judge_flag g29_before_print_flag\nM622 J0\n\n    M1002 gcode_claim_action : 13\n    G28 T145\n\nM623\n\n;===== home after wipe mouth end =======================\n\nM975 S1 ; turn on vibration supression\n;===== nozzle load line ===============================\nM975 S1\nG90\nM83\nT1000\n\nG1 X-13.5 Y0 Z10 F10000\nG1 E1.2 F500\nM400\nM1002 set_filament_type:UNKNOWN\nM109 S{nozzle_temperature[initial_extruder]}\nM400\n\nM412 S1 ;    ===turn on  filament runout detection===\nM400 P10\n\nG392 S0 ;turn on clog detect\n\nM620.3 W1; === turn on filament tangle detection===\nM400 S2\n\nM1002 set_filament_type:{filament_type[initial_no_support_extruder]}\n;M1002 set_flag extrude_cali_flag=1\nM1002 judge_flag extrude_cali_flag\nM622 J1\n    M1002 gcode_claim_action : 8\n    \n    M400\n    M900 K0.0 L1000.0 M1.0\n    G90\n    M83\n    G0 X68 Y-4 F30000\n    G0 Z0.3 F18000 ;Move to start position\n    M400\n    G0 X88 E10  F{outer_wall_volumetric_speed/(24/20)    * 60}\n    G0 X93 E.3742  F{outer_wall_volumetric_speed/(0.3*0.5)/4     * 60}\n    G0 X98 E.3742  F{outer_wall_volumetric_speed/(0.3*0.5)     * 60}\n    G0 X103 E.3742  F{outer_wall_volumetric_speed/(0.3*0.5)/4     * 60}\n    G0 X108 E.3742  F{outer_wall_volumetric_speed/(0.3*0.5)     * 60}\n    G0 X113 E.3742  F{outer_wall_volumetric_speed/(0.3*0.5)/4     * 60}\n    G0 Y0 Z0 F20000\n    M400\n    \n    G1 X-13.5 Y0 Z10 F10000\n    M400\n    \n    G1 E10 F{outer_wall_volumetric_speed/2.4*60}\n    M983 F{outer_wall_volumetric_speed/2.4} A0.3 H[nozzle_diameter]; cali dynamic extrusion compensation\n    M106 P1 S178\n    M400 S7\n    G1 X0 F18000\n    G1 X-13.5 F3000\n    G1 X0 F18000 ;wipe and shake\n    G1 X-13.5 F3000\n    G1 X0 F12000 ;wipe and shake\n    G1 X-13.5 F3000\n    M400\n    M106 P1 S0\n\n    M1002 judge_last_extrude_cali_success\n    M622 J0\n        M983 F{outer_wall_volumetric_speed/2.4} A0.3 H[nozzle_diameter]; cali dynamic extrusion compensation\n        M106 P1 S178\n        M400 S7\n        G1 X0 F18000\n        G1 X-13.5 F3000\n        G1 X0 F18000 ;wipe and shake\n        G1 X-13.5 F3000\n        G1 X0 F12000 ;wipe and shake\n        M400\n        M106 P1 S0\n    M623\n    \n    G1 X-13.5 F3000\n    M400\n    M984 A0.1 E1 S1 F{outer_wall_volumetric_speed/2.4} H[nozzle_diameter]\n    M106 P1 S178\n    M400 S7\n    G1 X0 F18000\n    G1 X-13.5 F3000\n    G1 X0 F18000 ;wipe and shake\n    G1 X-13.5 F3000\n    G1 X0 F12000 ;wipe and shake\n    G1 X-13.5 F3000\n    M400\n    M106 P1 S0\n\nM623 ; end of \"draw extrinsic para cali paint\"\n\n;===== extrude cali test ===============================\nM104 S{nozzle_temperature_initial_layer[initial_extruder]}\nG90\nM83\nG0 X68 Y-2.5 F30000\nG0 Z0.3 F18000 ;Move to start position\nG0 X88 E10  F{outer_wall_volumetric_speed/(24/20)    * 60}\nG0 X93 E.3742  F{outer_wall_volumetric_speed/(0.3*0.5)/4     * 60}\nG0 X98 E.3742  F{outer_wall_volumetric_speed/(0.3*0.5)     * 60}\nG0 X103 E.3742  F{outer_wall_volumetric_speed/(0.3*0.5)/4     * 60}\nG0 X108 E.3742  F{outer_wall_volumetric_speed/(0.3*0.5)     * 60}\nG0 X113 E.3742  F{outer_wall_volumetric_speed/(0.3*0.5)/4     * 60}\nG0 X115 Z0 F20000\nG0 Z5\nM400\n\n;========turn off light and wait extrude temperature =============\nM1002 gcode_claim_action : 0\n\nM400 ; wait all motion done before implement the emprical L parameters\n\n;===== for Textured PEI Plate , lower the nozzle as the nozzle was touching topmost of the texture when homing ==\n;curr_bed_type={curr_bed_type}\n{if curr_bed_type==\"Textured PEI Plate\"}\nG29.1 Z{-0.02} ; for Textured PEI Plate\n{endif}\n\nM960 S1 P0 ; turn off laser\nM960 S2 P0 ; turn off laser\nM106 S0 ; turn off fan\nM106 P2 S0 ; turn off big fan\nM106 P3 S0 ; turn off chamber fan\n\nM975 S1 ; turn on mech mode supression\nG90\nM83\nT1000\n\nM211 X0 Y0 Z0 ;turn off soft endstop\nM1007 S1\n\n\n\n
; machine_switch_extruder_time = 0
; machine_unload_filament_time = 34
; master_extruder_id = 1
; max_bridge_length = 0
; max_layer_height = 0.28
; max_travel_detour_distance = 0
; min_bead_width = 85%
; min_feature_size = 25%
; min_layer_height = 0.08
; minimum_sparse_infill_area = 15
; mmu_segmented_region_interlocking_depth = 0
; mmu_segmented_region_max_width = 0
; monotonic_travel_into_wall = 0%
; no_slow_down_for_cooling_on_outwalls = 0
; nozzle_diameter = 0.4
; nozzle_flush_dataset = 0
; nozzle_height = 4.76
; nozzle_temperature = 220
; nozzle_temperature_initial_layer = 220
; nozzle_temperature_range_high = 240
; nozzle_temperature_range_low = 190
; nozzle_type = stainless_steel
; nozzle_volume = 92
; nozzle_volume_type = Standard
; only_one_wall_first_layer = 0
; ooze_prevention = 0
; other_layers_print_sequence = 0
; other_layers_print_sequence_nums = 0
; outer_wall_acceleration = 5000
; outer_wall_jerk = 9
; outer_wall_line_width = 0.42
; outer_wall_speed = 200
; overhang_1_4_speed = 0
; overhang_2_4_speed = 50
; overhang_3_4_speed = 30
; overhang_4_4_speed = 10
; overhang_fan_speed = 100
; overhang_fan_threshold = 50%
; overhang_threshold_participating_cooling = 95%
; overhang_totally_speed = 10
; override_filament_scarf_seam_setting = 0
; override_process_overhang_speed = 0
; physical_extruder_map = 0
; post_process = 
; pre_start_fan_time = 2
; precise_outer_wall = 0
; precise_z_height = 0
; pressure_advance = 0.02
; prime_tower_brim_width = 3
; prime_tower_enable_framework = 0
; prime_tower_extra_rib_length = 0
; prime_tower_fillet_wall = 1
; prime_tower_flat_ironing = 0
; prime_tower_infill_gap = 150%
; prime_tower_lift_height = -1
; prime_tower_lift_speed = 90
; prime_tower_max_speed = 90
; prime_tower_rib_wall = 1
; prime_tower_rib_width = 8
; prime_tower_skip_points = 1
; prime_tower_width = 35
; prime_volume_mode = Default
; print_compatible_printers = "Bambu Lab A1 mini 0.4 nozzle"
; print_extruder_id = 1
; print_extruder_variant = "Direct Drive Standard"
; print_flow_ratio = 1
; print_in_clockwise = 0
; print_sequence = by layer
; print_settings_id = 0.20mm Standard @BBL A1M
; printable_area = 0x0,180x0,180x180,0x180
; printable_height = 180
; printer_extruder_id = 1
; printer_extruder_variant = "Direct Drive Standard"
; printer_model = Bambu Lab A1 mini
; printer_notes = 
; printer_settings_id = Bambu Lab A1 mini 0.4 nozzle
; printer_structure = i3
; printer_technology = FFF
; printer_variant = 0.4
; printing_by_object_gcode = 
; process_notes = 
; raft_contact_distance = 0.1
; raft_expansion = 1.5
; raft_first_layer_density = 90%
; raft_first_layer_expansion = -1
; raft_layers = 0
; reduce_crossing_wall = 0
; reduce_fan_stop_start_freq = 1
; reduce_infill_retraction_mode = Auto
; required_nozzle_HRC = 3
; resolution = 0.012
; retract_before_wipe = 0%
; retract_length_toolchange = 2
; retract_lift_above = 0
; retract_lift_below = 179
; retract_restart_extra = 0
; retract_restart_extra_toolchange = 0
; retract_when_changing_layer = 1
; retraction_distances_when_cut = 18
; retraction_distances_when_ec = 0
; retraction_length = 0.8
; retraction_minimum_travel = 1
; retraction_speed = 30
; role_base_wipe_speed = 1
; scan_first_layer = 0
; scarf_angle_threshold = 155
; seam_gap = 15%
; seam_placement_away_from_overhangs = 0
; seam_position = aligned
; seam_slope_conditional = 1
; seam_slope_entire_loop = 0
; seam_slope_gap = 0
; seam_slope_inner_walls = 1
; seam_slope_min_length = 10
; seam_slope_start_height = 10%
; seam_slope_steps = 10
; seam_slope_type = none
; silent_mode = 0
; single_extruder_multi_material = 1
; skeleton_infill_density = 15%
; skeleton_infill_line_width = 0.45
; skin_infill_density = 15%
; skin_infill_depth = 2
; skin_infill_line_width = 0.45
; skirt_distance = 2
; skirt_height = 1
; skirt_loops = 0
; skirt_per_object = 1
; slice_closing_radius = 0.049
; slicing_mode = regular
; slow_down_for_layer_cooling = 1
; slow_down_layer_time = 6
; slow_down_min_speed = 20
; slowdown_end_acc = 100000
; slowdown_end_height = 400
; slowdown_end_speed = 1000
; slowdown_start_acc = 100000
; slowdown_start_height = 0
; slowdown_start_speed = 1000
; small_perimeter_speed = 50%
; small_perimeter_threshold = 0
; smooth_coefficient = 80
; smooth_speed_discontinuity_area = 1
; solid_infill_filament = 0
; sparse_infill_acceleration = 100%
; sparse_infill_anchor = 400%
; sparse_infill_anchor_max = 20
; sparse_infill_density = 15%
; sparse_infill_filament = 0
; sparse_infill_lattice_angle_1 = -45
; sparse_infill_lattice_angle_2 = 45
; sparse_infill_line_width = 0.45
; sparse_infill_pattern = grid
; sparse_infill_speed = 270
; spiral_mode = 0
; spiral_mode_max_xy_smoothing = 200%
; spiral_mode_smooth = 0
; standby_temperature_delta = -5
; start_end_points = 30x-3,54x245
; supertack_plate_temp = 45
; supertack_plate_temp_initial_layer = 45
; support_air_filtration = 0
; support_angle = 0
; support_base_pattern = default
; support_base_pattern_spacing = 2.5
; support_bottom_interface_spacing = 0.5
; support_bottom_z_distance = 0.2
; support_chamber_temp_control = 0
; support_cooling_filter = 0
; support_critical_regions_only = 0
; support_expansion = 0
; support_fast_purge_mode = 0
; support_filament = 0
; support_interface_bottom_layers = 2
; support_interface_filament = 0
; support_interface_loop_pattern = 0
; support_interface_not_for_body = 1
; support_interface_pattern = auto
; support_interface_spacing = 0.5
; support_interface_speed = 80
; support_interface_top_layers = 2
; support_ironing_direction = 0
; support_ironing_flow = 10%
; support_ironing_inset = 0
; support_ironing_pattern = zig-zag
; support_ironing_spacing = 0.15
; support_ironing_speed = 30
; support_line_width = 0.42
; support_object_first_layer_gap = 0.2
; support_object_skip_flush = 0
; support_object_xy_distance = 0.35
; support_on_build_plate_only = 0
; support_remove_small_overhang = 1
; support_speed = 150
; support_style = default
; support_threshold_angle = 30
; support_top_z_distance = 0.2
; support_type = tree(auto)
; symmetric_infill_y_axis = 0
; temperature_vitrification = 45
; template_custom_gcode = 
; textured_plate_temp = 65
; textured_plate_temp_initial_layer = 65
; thick_bridges = 0
; thumbnail_size = 50x50
; time_lapse_gcode = ;===================== date: 20250206 =====================\n{if !spiral_mode && print_sequence != \"by object\"}\n; don't support timelapse gcode in spiral_mode and by object sequence for I3 structure printer\n; SKIPPABLE_START\n; SKIPTYPE: timelapse\nM622.1 S1 ; for prev firmware, default turned on\nM1002 judge_flag timelapse_record_flag\nM622 J1\nG92 E0\nG1 Z{max_layer_z + 0.4}\nG1 X0 Y{first_layer_center_no_wipe_tower[1]} F18000 ; move to safe pos\nG1 X-13.0 F3000 ; move to safe pos\nM400\nM1004 S5 P1  ; external shutter\nM400 P300\nM971 S11 C11 O0\nG92 E0\nG1 X0 F18000\nM623\n\n; SKIPTYPE: head_wrap_detect\nM622.1 S1\nM1002 judge_flag g39_3rd_layer_detect_flag\nM622 J1\n    ; enable nozzle clog detect at 3rd layer\n    {if layer_num == 2}\n      M400\n      G90\n      M83\n      M204 S5000\n      G0 Z2 F4000\n      G0 X187 Y178 F20000\n      G39 S1 X187 Y178\n      G0 Z2 F4000\n    {endif}\n\n\n    M622.1 S1\n    M1002 judge_flag g39_detection_flag\n    M622 J1\n      {if !in_head_wrap_detect_zone}\n        M622.1 S0\n        M1002 judge_flag g39_mass_exceed_flag\n        M622 J1\n        {if layer_num > 2}\n            G392 S0\n            M400\n            G90\n            M83\n            M204 S5000\n            G0 Z{max_layer_z + 0.4} F4000\n            G39.3 S1\n            G0 Z{max_layer_z + 0.4} F4000\n            G392 S0\n          {endif}\n        M623\n    {endif}\n    M623\nM623\n; SKIPPABLE_END\n{endif}\n\n\n
; timelapse_type = 0
; top_area_threshold = 200%
; top_color_penetration_layers = 5
; top_one_wall_type = all top
; top_shell_layers = 5
; top_shell_thickness = 1
; top_solid_infill_flow_ratio = 1
; top_surface_acceleration = 2000
; top_surface_density = 100%
; top_surface_jerk = 9
; top_surface_line_width = 0.42
; top_surface_pattern = monotonicline
; top_surface_speed = 200
; top_z_overrides_xy_distance = 0
; travel_acceleration = 10000
; travel_jerk = 9
; travel_short_distance_acceleration = 250
; travel_speed = 700
; travel_speed_z = 0
; tree_support_branch_angle = 45
; tree_support_branch_diameter = 2
; tree_support_branch_diameter_angle = 5
; tree_support_branch_distance = 5
; tree_support_wall_count = -1
; upward_compatible_machine = "Bambu Lab P1S 0.4 nozzle";"Bambu Lab P1P 0.4 nozzle";"Bambu Lab X1 0.4 nozzle";"Bambu Lab X1 Carbon 0.4 nozzle";"Bambu Lab X1E 0.4 nozzle";"Bambu Lab A1 0.4 nozzle";"Bambu Lab H2D 0.4 nozzle";"Bambu Lab H2D Pro 0.4 nozzle";"Bambu Lab H2S 0.4 nozzle";"Bambu Lab P2S 0.4 nozzle";"Bambu Lab H2C 0.4 nozzle";"Bambu Lab X2D 0.4 nozzle";"Bambu Lab A2L 0.4 nozzle"
; use_firmware_retraction = 0
; use_relative_e_distances = 1
; vertical_shell_speed = 80%
; volumetric_speed_coefficients = "0 0 0 0 0 0"
; wall_distribution_count = 1
; wall_filament = 0
; wall_generator = classic
; wall_loops = 2
; wall_sequence = inner wall/outer wall
; wall_transition_angle = 10
; wall_transition_filter_deviation = 25%
; wall_transition_length = 100%
; wipe = 1
; wipe_distance = 2
; wipe_speed = 80%
; wipe_tower_no_sparse_layers = 0
; wipe_tower_rotation_angle = 0
; wipe_tower_x = 15
; wipe_tower_y = 220
; wrapping_detection_gcode = 
; wrapping_detection_layers = 20
; wrapping_exclude_area = 
; xy_contour_compensation = 0
; xy_hole_compensation = 0
; z_direction_outwall_speed_continuous = 0
; z_hop = 0.4
; z_hop_types = Auto Lift
; CONFIG_BLOCK_END

; EXECUTABLE_BLOCK_START
M73 P0 R18
M201 X6000 Y6000 Z1500 E5000
M203 X500 Y500 Z30 E30
M204 P20000 R5000 T20000
M205 X9.00 Y9.00 Z5.00 E3.00
M106 S0
; FEATURE: Custom
;===== machine: A1 mini =========================
;===== date: 20260513 ==================

;===== start to heat heatbead&hotend==========
M1002 gcode_claim_action : 2
M1002 set_filament_type:PLA
M104 S170
M140 S65
G392 S0 ;turn off clog detect
M9833.2
;=====start printer sound ===================
M17
M400 S1
M1006 S1
M1006 A0 B0 L100 C37 D10 M100 E37 F10 N100
M1006 A0 B0 L100 C41 D10 M100 E41 F10 N100
M1006 A0 B0 L100 C44 D10 M100 E44 F10 N100
M1006 A0 B10 L100 C0 D10 M100 E0 F10 N100
M1006 A43 B10 L100 C39 D10 M100 E46 F10 N100
M1006 A0 B0 L100 C0 D10 M100 E0 F10 N100
M1006 A0 B0 L100 C39 D10 M100 E43 F10 N100
M1006 A0 B0 L100 C0 D10 M100 E0 F10 N100
M1006 A0 B0 L100 C41 D10 M100 E41 F10 N100
M1006 A0 B0 L100 C44 D10 M100 E44 F10 N100
M1006 A0 B0 L100 C49 D10 M100 E49 F10 N100
M1006 A0 B0 L100 C0 D10 M100 E0 F10 N100
M1006 A44 B10 L100 C39 D10 M100 E48 F10 N100
M1006 A0 B0 L100 C0 D10 M100 E0 F10 N100
M1006 A0 B0 L100 C39 D10 M100 E44 F10 N100
M1006 A0 B0 L100 C0 D10 M100 E0 F10 N100
M1006 A43 B10 L100 C39 D10 M100 E46 F10 N100
M1006 W
M18
;=====avoid end stop =================
G91
G380 S2 Z30 F1200
G380 S3 Z-20 F1200
G1 Z5 F1200
G90

;===== reset machine status =================
M204 S6000

M630 S0 P0
G91
M17 Z0.3 ; lower the z-motor current

G90
M17 X0.7 Y0.9 Z0.5 ; reset motor current to default
M960 S5 P1 ; turn on logo lamp
G90
M83
M220 S100 ;Reset Feedrate
M221 S100 ;Reset Flowrate
M73.2   R1.0 ;Reset left time magnitude
;====== cog noise reduction=================
M982.2 S1 ; turn on cog noise reduction

;===== prepare print temperature and material ==========
M400
M18
M109 S100 H170
M104 S170
M400
M17
M400
G28 X

M211 X0 Y0 Z0 ;turn off soft endstop ; turn off soft endstop to prevent protential logic problem

M975 S1 ; turn on

G1 X0.0 F30000
G1 X-13.5 F3000

M620 M ;enable remap
M620 S0A   ; switch material if AMS exist
    G392 S0 ;turn on clog detect
    M1002 gcode_claim_action : 4
    M400
    M1002 set_filament_type:UNKNOWN
    M109 S220

    M104 S220

    M400
    T0
    G1 X-13.5 F3000
    M400

    M620.1 E F523.843 T220
    M109 S220 ;set nozzle to common flush temp

    M106 P1 S0
    G92 E0
M73 P2 R18
    G1 E50 F200
    M400
    M1002 set_filament_type:PLA

    M104 S220

    G92 E0
    G1 E50 F523.843
    M400
    M106 P1 S178
    G92 E0
M73 P3 R18
    G1 E5 F523.843
    M109 S200 ; drop nozzle temp, make filament shink a bit
    M104 S180
    G92 E0
M73 P4 R17
    G1 E-0.5 F300

    G1 X0 F30000
    G1 X-13.5 F3000
    G1 X0 F30000 ;wipe and shake
    G1 X-13.5 F3000
    G1 X0 F12000 ;wipe and shake
    G1 X0 F30000
    G1 X-13.5 F3000
    M109 S180
    G392 S0 ;turn off clog detect
M621 S0A

M400
M106 P1 S0
;===== prepare print temperature and material end =====


;===== mech mode fast check============================
M1002 gcode_claim_action : 3
G0 X25 Y175 F20000 ; find a soft place to home
;M104 S0
G28 Z P0 T300; home z with low precision,permit 300deg temperature
G29.2 S0 ; turn off ABL
M104 S170

; build plate detect
M1002 judge_flag build_plate_detect_flag
M622 S1
  G39.4
  M400
M623

G1 Z5 F3000
G1 X90 Y-1 F30000
M400 P200
M970.3 Q1 A7 K0 O2
M974 Q1 S2 P0

G1 X90 Y0 Z5 F30000
M400 P200
M970 Q0 A10 B50 C90 H15 K0 M20 O3
M974 Q0 S2 P0

M975 S1
G1 F30000
G1 X-1 Y10
G28 X ; re-home XY

;===== wipe nozzle ===============================
M1002 gcode_claim_action : 14
M975 S1

M104 S170 ; set temp down to heatbed acceptable
M106 S255 ; turn on fan (G28 has turn off fan)
M211 S; push soft endstop status
M211 X0 Y0 Z0 ;turn off Z axis endstop

M83
G1 E-1 F500
G90
M83

M109 S170
M104 S140
G0 X90 Y-4 F30000
G380 S3 Z-5 F1200
M73 P27 R13
G1 Z2 F1200
G1 X91 F10000
G380 S3 Z-5 F1200
G1 Z2 F1200
G1 X92 F10000
G380 S3 Z-5 F1200
G1 Z2 F1200
G1 X93 F10000
G380 S3 Z-5 F1200
G1 Z2 F1200
G1 X94 F10000
G380 S3 Z-5 F1200
G1 Z2 F1200
G1 X95 F10000
G380 S3 Z-5 F1200
G1 Z2 F1200
G1 X96 F10000
G380 S3 Z-5 F1200
G1 Z2 F1200
G1 X97 F10000
G380 S3 Z-5 F1200
G1 Z2 F1200
G1 X98 F10000
G380 S3 Z-5 F1200
G1 Z2 F1200
G1 X99 F10000
G380 S3 Z-5 F1200
G1 Z2 F1200
G1 X99 F10000
G380 S3 Z-5 F1200
G1 Z2 F1200
G1 X99 F10000
G380 S3 Z-5 F1200
G1 Z2 F1200
G1 X99 F10000
G380 S3 Z-5 F1200
G1 Z2 F1200
G1 X99 F10000
G380 S3 Z-5 F1200

G1 Z5 F30000
;;;;;;;;;;;;;;;;;;;;;;;;;;;;;;
G1 X25 Y175 F30000.1 ;Brush material
G1 Z0.2 F30000.1
G1 Y185
G91
G1 X-30 F30000
G1 Y-2
G1 X27
G1 Y1.5
G1 X-28
G1 Y-2
G1 X30
G1 Y1.5
G1 X-30
G90
M83

G1 Z5 F3000
G0 X50 Y175 F20000 ; find a soft place to home
G28 Z P0 T300; home z with low precision, permit 300deg temperature
G29.2 S0 ; turn off ABL

G0 X85 Y185 F10000 ;move to exposed steel surface and stop the nozzle
G0 Z-1.01 F10000
G91

M73 P28 R13
G2 I1 J0 X2 Y0 F2000.1
G2 I-0.75 J0 X-1.5
G2 I1 J0 X2
G2 I-0.75 J0 X-1.5
G2 I1 J0 X2
G2 I-0.75 J0 X-1.5
G2 I1 J0 X2
G2 I-0.75 J0 X-1.5
G2 I1 J0 X2
G2 I-0.75 J0 X-1.5
G2 I1 J0 X2
G2 I-0.75 J0 X-1.5
G2 I1 J0 X2
G2 I-0.75 J0 X-1.5
G2 I1 J0 X2
G2 I-0.75 J0 X-1.5
G2 I1 J0 X2
G2 I-0.75 J0 X-1.5
G2 I1 J0 X2
G2 I-0.75 J0 X-1.5

G90
G1 Z5 F30000
G1 X25 Y175 F30000.1 ;Brush material
G1 Z0.2 F30000.1
G1 Y185
G91
G1 X-30 F30000
G1 Y-2
G1 X27
G1 Y1.5
G1 X-28
G1 Y-2
G1 X30
G1 Y1.5
G1 X-30
G90
M83

G1 Z5
G0 X55 Y175 F20000 ; find a soft place to home
G28 Z P0 T300; home z with low precision, permit 300deg temperature
G29.2 S0 ; turn off ABL

G1 Z10
G1 X85 Y185
G1 Z-1.01
G1 X95
G1 X90

M211 R; pop softend status

M106 S0 ; turn off fan , too noisy
;===== wipe nozzle end ================================


;===== wait heatbed  ====================
M1002 gcode_claim_action:54
M104 S0
M190 S65;set bed temp
M109 S140

G1 Z5 F3000
G29.2 S1
G1 X10 Y10 F20000

;===== bed leveling ==================================
;M1002 set_flag g29_before_print_flag=1
M1002 judge_flag g29_before_print_flag
M622 J1
    M1002 gcode_claim_action : 1
    G29 A1 X80 Y80 I20 J20
    M400
    M500 ; save cali data
M623
;===== bed leveling end ================================

;===== home after wipe mouth============================
M1002 judge_flag g29_before_print_flag
M622 J0

    M1002 gcode_claim_action : 13
    G28 T145

M623

;===== home after wipe mouth end =======================

M975 S1 ; turn on vibration supression
;===== nozzle load line ===============================
M975 S1
G90
M83
T1000

G1 X-13.5 Y0 Z10 F10000
G1 E1.2 F500
M400
M1002 set_filament_type:UNKNOWN
M109 S220
M400

M412 S1 ;    ===turn on  filament runout detection===
M400 P10

G392 S0 ;turn on clog detect

M620.3 W1; === turn on filament tangle detection===
M400 S2

M1002 set_filament_type:PLA
;M1002 set_flag extrude_cali_flag=1
M1002 judge_flag extrude_cali_flag
M622 J1
    M1002 gcode_claim_action : 8
    
    M400
    M900 K0.0 L1000.0 M1.0
    G90
    M83
    G0 X68 Y-4 F30000
    G0 Z0.3 F18000 ;Move to start position
    M400
    G0 X88 E10  F904.991
    G0 X93 E.3742  F1508.32
    G0 X98 E.3742  F6033.27
    G0 X103 E.3742  F1508.32
    G0 X108 E.3742  F6033.27
    G0 X113 E.3742  F1508.32
    G0 Y0 Z0 F20000
    M400
    
    G1 X-13.5 Y0 Z10 F10000
    M400
    
    G1 E10 F377.08
    M983 F6.28466 A0.3 H0.4; cali dynamic extrusion compensation
    M106 P1 S178
    M400 S7
    G1 X0 F18000
    G1 X-13.5 F3000
    G1 X0 F18000 ;wipe and shake
    G1 X-13.5 F3000
    G1 X0 F12000 ;wipe and shake
    G1 X-13.5 F3000
    M400
    M106 P1 S0

    M1002 judge_last_extrude_cali_success
    M622 J0
        M983 F6.28466 A0.3 H0.4; cali dynamic extrusion compensation
        M106 P1 S178
        M400 S7
        G1 X0 F18000
        G1 X-13.5 F3000
        G1 X0 F18000 ;wipe and shake
        G1 X-13.5 F3000
        G1 X0 F12000 ;wipe and shake
        M400
        M106 P1 S0
    M623
    
M73 P29 R13
    G1 X-13.5 F3000
    M400
    M984 A0.1 E1 S1 F6.28466 H0.4
    M106 P1 S178
    M400 S7
    G1 X0 F18000
    G1 X-13.5 F3000
    G1 X0 F18000 ;wipe and shake
    G1 X-13.5 F3000
    G1 X0 F12000 ;wipe and shake
    G1 X-13.5 F3000
    M400
    M106 P1 S0

M623 ; end of "draw extrinsic para cali paint"

;===== extrude cali test ===============================
M104 S220
G90
M83
G0 X68 Y-2.5 F30000
G0 Z0.3 F18000 ;Move to start position
G0 X88 E10  F904.991
G0 X93 E.3742  F1508.32
G0 X98 E.3742  F6033.27
G0 X103 E.3742  F1508.32
G0 X108 E.3742  F6033.27
G0 X113 E.3742  F1508.32
G0 X115 Z0 F20000
G0 Z5
M400

;========turn off light and wait extrude temperature =============
M1002 gcode_claim_action : 0

M400 ; wait all motion done before implement the emprical L parameters

;===== for Textured PEI Plate , lower the nozzle as the nozzle was touching topmost of the texture when homing ==
;curr_bed_type=Textured PEI Plate

G29.1 Z-0.02 ; for Textured PEI Plate


M960 S1 P0 ; turn off laser
M960 S2 P0 ; turn off laser
M106 S0 ; turn off fan
M106 P2 S0 ; turn off big fan
M106 P3 S0 ; turn off chamber fan

M975 S1 ; turn on mech mode supression
G90
M83
T1000

M211 X0 Y0 Z0 ;turn off soft endstop
M1007 S1



; MACHINE_START_GCODE_END
; filament start gcode
M106 P3 S200


;VT0 H-1
G90
G21
M83 ; use relative distances for extrusion
M981 S1 P20000 ;open spaghetti detector
; CHANGE_LAYER
; Z_HEIGHT: 0.2
; LAYER_HEIGHT: 0.2
G1 E-.8 F1800
; layer num/total_layer_count: 1/100
; update layer progress
M73 L1
M991 S0 P0 ;notify layer change
M106 S0
; OBJECT_ID: 15
G1 X99.293 Y99.293 F42000
M204 S6000
G1 Z.4
G1 Z.2
M73 P30 R13
G1 E.8 F1800
; FEATURE: Inner wall
; LINE_WIDTH: 0.5
G1 F3000
M204 S500
G1 X80.707 Y99.293 E.69225
G1 X80.707 Y80.707 E.69225
G1 X99.293 Y80.707 E.69225
G1 X99.293 Y99.233 E.69002
M204 S6000
M73 P31 R12
G1 X99.75 Y99.75 F42000
; FEATURE: Outer wall
G1 F3000
M204 S500
G1 X80.25 Y99.75 E.7263
G1 X80.25 Y80.25 E.7263
G1 X99.75 Y80.25 E.7263
G1 X99.75 Y99.69 E.72407
; WIPE_START
G1 X97.75 Y99.696 E-.76
; WIPE_END
G1 E-.04 F1800
M204 S6000
G17
G3 Z.6 I1.217 J0 P1  F42000
;===================== date: 20250206 =====================

; don't support timelapse gcode in spiral_mode and by object sequence for I3 structure printer
; SKIPPABLE_START
; SKIPTYPE: timelapse
M622.1 S1 ; for prev firmware, default turned on
M1002 judge_flag timelapse_record_flag
M622 J1
G92 E0
G1 Z0.6
G1 X0 Y90 F18000 ; move to safe pos
G1 X-13.0 F3000 ; move to safe pos
M400
M1004 S5 P1  ; external shutter
M400 P300
M971 S11 C11 O0
G92 E0
G1 X0 F18000
M623

; SKIPTYPE: head_wrap_detect
M622.1 S1
M1002 judge_flag g39_3rd_layer_detect_flag
M622 J1
    ; enable nozzle clog detect at 3rd layer
    


    M622.1 S1
    M1002 judge_flag g39_detection_flag
    M622 J1
      
        M622.1 S0
        M1002 judge_flag g39_mass_exceed_flag
        M622 J1
        
        M623
    
    M623
M623
; SKIPPABLE_END




G1 X99.11 Y81.823 F42000
G1 Z.2
G1 E.8 F1800
; FEATURE: Bottom surface
; LINE_WIDTH: 0.5042
G1 F6300
M204 S500
G1 X98.383 Y81.096 E.03866
G1 X97.731 Y81.096 E.02452
G1 X98.904 Y82.269 E.0624
G1 X98.904 Y82.922 E.02452
G1 X97.078 Y81.096 E.09708
G1 X96.426 Y81.096 E.02452
G1 X98.904 Y83.574 E.13176
G1 X98.904 Y84.226 E.02452
G1 X95.774 Y81.096 E.16643
G1 X95.121 Y81.096 E.02452
G1 X98.904 Y84.879 E.20111
G1 X98.904 Y85.531 E.02452
G1 X94.469 Y81.096 E.23579
G1 X93.816 Y81.096 E.02452
G1 X98.904 Y86.184 E.27047
G1 X98.904 Y86.836 E.02452
G1 X93.164 Y81.096 E.30514
G1 X92.512 Y81.096 E.02452
M73 P32 R12
G1 X98.904 Y87.488 E.33982
G1 X98.904 Y88.141 E.02452
G1 X91.859 Y81.096 E.3745
G1 X91.207 Y81.096 E.02452
G1 X98.904 Y88.793 E.40918
G1 X98.904 Y89.445 E.02452
G1 X90.555 Y81.096 E.44385
G1 X89.902 Y81.096 E.02452
G1 X98.904 Y90.098 E.47853
G1 X98.904 Y90.75 E.02452
G1 X89.25 Y81.096 E.51321
G1 X88.598 Y81.096 E.02452
G1 X98.904 Y91.402 E.54789
G1 X98.904 Y92.055 E.02452
G1 X87.945 Y81.096 E.58256
G1 X87.293 Y81.096 E.02452
G1 X98.904 Y92.707 E.61724
G1 X98.904 Y93.359 E.02452
G1 X86.641 Y81.096 E.65192
G1 X85.988 Y81.096 E.02452
G1 X98.904 Y94.012 E.6866
G1 X98.904 Y94.664 E.02452
G1 X85.336 Y81.096 E.72128
G1 X84.684 Y81.096 E.02452
G1 X98.904 Y95.316 E.75595
G1 X98.904 Y95.969 E.02452
G1 X84.031 Y81.096 E.79063
G1 X83.379 Y81.096 E.02452
G1 X98.904 Y96.621 E.82531
G1 X98.904 Y97.273 E.02452
G1 X82.727 Y81.096 E.85999
G1 X82.074 Y81.096 E.02452
G1 X98.904 Y97.926 E.89466
G1 X98.904 Y98.578 E.02452
G1 X81.422 Y81.096 E.92934
G1 X81.096 Y81.096 E.01226
G1 X81.096 Y81.422 E.01226
G1 X98.578 Y98.904 E.92935
G1 X97.926 Y98.904 E.02452
G1 X81.096 Y82.074 E.89467
G1 X81.096 Y82.726 E.02452
G1 X97.274 Y98.904 E.86
G1 X96.621 Y98.904 E.02452
G1 X81.096 Y83.379 E.82532
G1 X81.096 Y84.031 E.02452
G1 X95.969 Y98.904 E.79064
G1 X95.317 Y98.904 E.02452
G1 X81.096 Y84.683 E.75596
G1 X81.096 Y85.336 E.02452
G1 X94.664 Y98.904 E.72129
G1 X94.012 Y98.904 E.02452
G1 X81.096 Y85.988 E.68661
G1 X81.096 Y86.64 E.02452
G1 X93.36 Y98.904 E.65193
G1 X92.707 Y98.904 E.02452
G1 X81.096 Y87.293 E.61725
G1 X81.096 Y87.945 E.02452
G1 X92.055 Y98.904 E.58257
G1 X91.403 Y98.904 E.02452
G1 X81.096 Y88.598 E.5479
G1 X81.096 Y89.25 E.02452
G1 X90.75 Y98.904 E.51322
G1 X90.098 Y98.904 E.02452
G1 X81.096 Y89.902 E.47854
G1 X81.096 Y90.555 E.02452
G1 X89.445 Y98.904 E.44387
G1 X88.793 Y98.904 E.02452
G1 X81.096 Y91.207 E.40919
G1 X81.096 Y91.859 E.02452
M73 P33 R12
G1 X88.141 Y98.904 E.37451
G1 X87.488 Y98.904 E.02452
G1 X81.096 Y92.512 E.33983
G1 X81.096 Y93.164 E.02452
G1 X86.836 Y98.904 E.30515
G1 X86.184 Y98.904 E.02452
G1 X81.096 Y93.816 E.27048
G1 X81.096 Y94.469 E.02452
G1 X85.531 Y98.904 E.2358
G1 X84.879 Y98.904 E.02452
G1 X81.096 Y95.121 E.20112
G1 X81.096 Y95.773 E.02452
G1 X84.227 Y98.904 E.16644
G1 X83.574 Y98.904 E.02452
G1 X81.096 Y96.426 E.13177
G1 X81.096 Y97.078 E.02452
G1 X82.922 Y98.904 E.09709
G1 X82.27 Y98.904 E.02452
G1 X81.096 Y97.73 E.06241
G1 X81.096 Y98.383 E.02452
G1 X81.823 Y99.11 E.03867
; CHANGE_LAYER
; Z_HEIGHT: 0.4
; LAYER_HEIGHT: 0.2
; WIPE_START
G1 F6300
G1 X81.096 Y98.383 E-.39091
G1 X81.096 Y97.73 E-.24789
G1 X81.321 Y97.956 E-.1212
; WIPE_END
G1 E-.04 F1800
; layer num/total_layer_count: 2/100
; update layer progress
M73 L2
M991 S0 P1 ;notify layer change
M106 S201.45
; open powerlost recovery
M1003 S1
; OBJECT_ID: 15
M204 S10000
G17
G3 Z.6 I-.097 J1.213 P1  F42000
G1 X99.398 Y99.398 Z.6
G1 Z.4
G1 E.8 F1800
; FEATURE: Inner wall
; LINE_WIDTH: 0.45
G1 F12498
M204 S6000
G1 X80.602 Y99.398 E.62349
G1 X80.602 Y80.602 E.62349
G1 X99.398 Y80.602 E.62349
G1 X99.398 Y99.338 E.6215
M204 S250
G1 X99.79 Y99.79 F42000
; FEATURE: Outer wall
; LINE_WIDTH: 0.42
G1 F12000
M204 S5000
G1 X80.21 Y99.79 E.60164
G1 X80.21 Y80.21 E.60164
G1 X99.79 Y80.21 E.60164
G1 X99.79 Y99.73 E.5998
; WIPE_START
M204 S6000
G1 X97.79 Y99.736 E-.76
; WIPE_END
G1 E-.04 F1800
M204 S10000
G17
G3 Z.8 I1.217 J0 P1  F42000
;===================== date: 20250206 =====================

; don't support timelapse gcode in spiral_mode and by object sequence for I3 structure printer
; SKIPPABLE_START
; SKIPTYPE: timelapse
M622.1 S1 ; for prev firmware, default turned on
M1002 judge_flag timelapse_record_flag
M622 J1
G92 E0
G1 Z0.8
G1 X0 Y90 F18000 ; move to safe pos
G1 X-13.0 F3000 ; move to safe pos
M400
M1004 S5 P1  ; external shutter
M400 P300
M971 S11 C11 O0
G92 E0
G1 X0 F18000
M623

; SKIPTYPE: head_wrap_detect
M622.1 S1
M1002 judge_flag g39_3rd_layer_detect_flag
M622 J1
    ; enable nozzle clog detect at 3rd layer
    


    M622.1 S1
    M1002 judge_flag g39_detection_flag
    M622 J1
      
        M622.1 S0
        M1002 judge_flag g39_mass_exceed_flag
        M622 J1
        
        M623
    
    M623
M623
; SKIPPABLE_END




G1 X98.467 Y99.234 F42000
G1 Z.4
G1 E.8 F1800
; FEATURE: Internal solid infill
; LINE_WIDTH: 0.42222
G1 F12498
M204 S6000
G1 X99.065 Y98.637 E.02611
G1 X99.065 Y98.101 E.01658
G1 X98.101 Y99.065 E.04214
G1 X97.564 Y99.065 E.01658
G1 X99.065 Y97.564 E.06559
G1 X99.065 Y97.028 E.01658
G1 X97.028 Y99.065 E.08903
G1 X96.491 Y99.065 E.01658
G1 X99.065 Y96.491 E.11248
G1 X99.065 Y95.955 E.01658
G1 X95.955 Y99.065 E.13593
G1 X95.419 Y99.065 E.01658
G1 X99.065 Y95.419 E.15937
G1 X99.065 Y94.882 E.01658
G1 X94.882 Y99.065 E.18282
G1 X94.346 Y99.065 E.01658
G1 X99.065 Y94.346 E.20627
G1 X99.065 Y93.809 E.01658
G1 X93.809 Y99.065 E.22971
G1 X93.273 Y99.065 E.01658
G1 X99.065 Y93.273 E.25316
G1 X99.065 Y92.737 E.01658
G1 X92.737 Y99.065 E.27661
G1 X92.2 Y99.065 E.01658
G1 X99.065 Y92.2 E.30005
G1 X99.065 Y91.664 E.01658
G1 X91.664 Y99.065 E.3235
G1 X91.127 Y99.065 E.01658
G1 X99.065 Y91.127 E.34695
G1 X99.065 Y90.591 E.01658
G1 X90.591 Y99.065 E.3704
G1 X90.054 Y99.065 E.01658
G1 X99.065 Y90.054 E.39384
G1 X99.065 Y89.518 E.01658
G1 X89.518 Y99.065 E.41729
G1 X88.982 Y99.065 E.01658
G1 X99.065 Y88.982 E.44074
G1 X99.065 Y88.445 E.01658
G1 X88.445 Y99.065 E.46418
G1 X87.909 Y99.065 E.01658
M73 P34 R12
G1 X99.065 Y87.909 E.48763
G1 X99.065 Y87.372 E.01658
G1 X87.372 Y99.065 E.51108
G1 X86.836 Y99.065 E.01658
G1 X99.065 Y86.836 E.53452
G1 X99.065 Y86.3 E.01658
G1 X86.3 Y99.065 E.55797
G1 X85.763 Y99.065 E.01658
G1 X99.065 Y85.763 E.58142
G1 X99.065 Y85.227 E.01658
G1 X85.227 Y99.065 E.60487
G1 X84.69 Y99.065 E.01658
G1 X99.065 Y84.69 E.62831
G1 X99.065 Y84.154 E.01658
G1 X84.154 Y99.065 E.65176
G1 X83.618 Y99.065 E.01658
G1 X99.065 Y83.618 E.67521
G1 X99.065 Y83.081 E.01658
G1 X83.081 Y99.065 E.69865
G1 X82.545 Y99.065 E.01658
G1 X99.065 Y82.545 E.7221
G1 X99.065 Y82.008 E.01658
G1 X82.008 Y99.065 E.74555
G1 X81.472 Y99.065 E.01658
G1 X99.065 Y81.472 E.76899
G1 X99.065 Y80.935 E.01658
G1 X80.935 Y99.065 E.79244
G1 X80.935 Y98.528 E.01657
G1 X98.528 Y80.935 E.76901
G1 X97.992 Y80.935 E.01658
G1 X80.935 Y97.992 E.74556
G1 X80.935 Y97.456 E.01658
G1 X97.456 Y80.935 E.72211
G1 X96.919 Y80.935 E.01658
G1 X80.935 Y96.919 E.69867
G1 X80.935 Y96.383 E.01658
G1 X96.383 Y80.935 E.67522
G1 X95.846 Y80.935 E.01658
G1 X80.935 Y95.846 E.65177
G1 X80.935 Y95.31 E.01658
G1 X95.31 Y80.935 E.62833
G1 X94.774 Y80.935 E.01658
G1 X80.935 Y94.774 E.60488
G1 X80.935 Y94.237 E.01658
G1 X94.237 Y80.935 E.58143
G1 X93.701 Y80.935 E.01658
G1 X80.935 Y93.701 E.55799
G1 X80.935 Y93.164 E.01658
G1 X93.164 Y80.935 E.53454
G1 X92.628 Y80.935 E.01658
G1 X80.935 Y92.628 E.51109
G1 X80.935 Y92.092 E.01658
G1 X92.092 Y80.935 E.48765
G1 X91.555 Y80.935 E.01658
G1 X80.935 Y91.555 E.4642
G1 X80.935 Y91.019 E.01658
G1 X91.019 Y80.935 E.44075
G1 X90.482 Y80.935 E.01658
G1 X80.935 Y90.482 E.4173
G1 X80.935 Y89.946 E.01658
G1 X89.946 Y80.935 E.39386
G1 X89.409 Y80.935 E.01658
G1 X80.935 Y89.409 E.37041
G1 X80.935 Y88.873 E.01658
G1 X88.873 Y80.935 E.34696
G1 X88.337 Y80.935 E.01658
G1 X80.935 Y88.337 E.32352
G1 X80.935 Y87.8 E.01658
G1 X87.8 Y80.935 E.30007
G1 X87.264 Y80.935 E.01658
G1 X80.935 Y87.264 E.27662
G1 X80.935 Y86.727 E.01658
G1 X86.727 Y80.935 E.25318
G1 X86.191 Y80.935 E.01658
G1 X80.935 Y86.191 E.22973
G1 X80.935 Y85.655 E.01658
G1 X85.655 Y80.935 E.20628
G1 X85.118 Y80.935 E.01658
G1 X80.935 Y85.118 E.18283
G1 X80.935 Y84.582 E.01658
G1 X84.582 Y80.935 E.15939
G1 X84.045 Y80.935 E.01658
G1 X80.935 Y84.045 E.13594
G1 X80.935 Y83.509 E.01658
G1 X83.509 Y80.935 E.11249
G1 X82.973 Y80.935 E.01658
G1 X80.935 Y82.973 E.08905
G1 X80.935 Y82.436 E.01658
G1 X82.436 Y80.935 E.0656
G1 X81.9 Y80.935 E.01658
G1 X80.935 Y81.9 E.04215
G1 X80.935 Y81.363 E.01658
G1 X81.533 Y80.766 E.02612
; CHANGE_LAYER
; Z_HEIGHT: 0.6
; LAYER_HEIGHT: 0.2
; WIPE_START
G1 F15000
G1 X80.935 Y81.363 E-.32117
G1 X80.935 Y81.9 E-.20384
G1 X81.373 Y81.462 E-.235
; WIPE_END
G1 E-.04 F1800
; layer num/total_layer_count: 3/100
; update layer progress
M73 L3
M991 S0 P2 ;notify layer change
; OBJECT_ID: 15
M204 S10000
G17
G3 Z.8 I-.858 J.863 P1  F42000
G1 X99.398 Y99.398 Z.8
G1 Z.6
G1 E.8 F1800
; FEATURE: Inner wall
; LINE_WIDTH: 0.45
G1 F12428
M204 S6000
G1 X80.602 Y99.398 E.62349
G1 X80.602 Y80.602 E.62349
G1 X99.398 Y80.602 E.62349
G1 X99.398 Y99.338 E.6215
M204 S250
G1 X99.79 Y99.79 F42000
; FEATURE: Outer wall
; LINE_WIDTH: 0.42
G1 F12000
M204 S5000
G1 X80.21 Y99.79 E.60164
G1 X80.21 Y80.21 E.60164
G1 X99.79 Y80.21 E.60164
G1 X99.79 Y99.73 E.5998
; WIPE_START
M204 S6000
G1 X97.79 Y99.736 E-.76
; WIPE_END
G1 E-.04 F1800
M204 S10000
G17
G3 Z1 I1.217 J0 P1  F42000
;===================== date: 20250206 =====================

; don't support timelapse gcode in spiral_mode and by object sequence for I3 structure printer
; SKIPPABLE_START
; SKIPTYPE: timelapse
M622.1 S1 ; for prev firmware, default turned on
M1002 judge_flag timelapse_record_flag
M622 J1
G92 E0
G1 Z1
G1 X0 Y90 F18000 ; move to safe pos
G1 X-13.0 F3000 ; move to safe pos
M400
M1004 S5 P1  ; external shutter
M400 P300
M971 S11 C11 O0
G92 E0
G1 X0 F18000
M623

; SKIPTYPE: head_wrap_detect
M622.1 S1
M1002 judge_flag g39_3rd_layer_detect_flag
M622 J1
    ; enable nozzle clog detect at 3rd layer
    
      M400
      G90
      M83
      M204 S5000
      G0 Z2 F4000
      G0 X187 Y178 F20000
      G39 S1 X187 Y178
      G0 Z2 F4000
    


    M622.1 S1
    M1002 judge_flag g39_detection_flag
    M622 J1
      
        M622.1 S0
        M1002 judge_flag g39_mass_exceed_flag
        M622 J1
        
        M623
    
    M623
M623
; SKIPPABLE_END




G1 Z1.000
G1 X80.766 Y98.467 F42000
G1 Z.6
G1 E.8 F1800
; FEATURE: Internal solid infill
; LINE_WIDTH: 0.42222
G1 F12428
M204 S6000
G1 X81.363 Y99.065 E.02612
G1 X81.9 Y99.065 E.01658
G1 X80.935 Y98.1 E.04215
G1 X80.935 Y97.564 E.01658
G1 X82.436 Y99.065 E.0656
G1 X82.973 Y99.065 E.01658
G1 X80.935 Y97.027 E.08905
G1 X80.935 Y96.491 E.01658
G1 X83.509 Y99.065 E.11249
G1 X84.045 Y99.065 E.01658
G1 X80.935 Y95.955 E.13594
G1 X80.935 Y95.418 E.01658
G1 X84.582 Y99.065 E.15939
G1 X85.118 Y99.065 E.01658
G1 X80.935 Y94.882 E.18284
G1 X80.935 Y94.345 E.01658
G1 X85.655 Y99.065 E.20628
G1 X86.191 Y99.065 E.01658
G1 X80.935 Y93.809 E.22973
G1 X80.935 Y93.273 E.01658
G1 X86.727 Y99.065 E.25318
G1 X87.264 Y99.065 E.01658
G1 X80.935 Y92.736 E.27662
G1 X80.935 Y92.2 E.01658
G1 X87.8 Y99.065 E.30007
G1 X88.337 Y99.065 E.01658
G1 X80.935 Y91.663 E.32352
G1 X80.935 Y91.127 E.01658
G1 X88.873 Y99.065 E.34696
G1 X89.409 Y99.065 E.01658
G1 X80.935 Y90.591 E.37041
G1 X80.935 Y90.054 E.01658
G1 X89.946 Y99.065 E.39386
G1 X90.482 Y99.065 E.01658
G1 X80.935 Y89.518 E.4173
G1 X80.935 Y88.981 E.01658
G1 X91.019 Y99.065 E.44075
G1 X91.555 Y99.065 E.01658
G1 X80.935 Y88.445 E.4642
G1 X80.935 Y87.909 E.01658
G1 X92.092 Y99.065 E.48764
G1 X92.628 Y99.065 E.01658
G1 X80.935 Y87.372 E.51109
G1 X80.935 Y86.836 E.01658
G1 X93.164 Y99.065 E.53454
G1 X93.701 Y99.065 E.01658
G1 X80.935 Y86.299 E.55799
G1 X80.935 Y85.763 E.01658
G1 X94.237 Y99.065 E.58143
G1 X94.774 Y99.065 E.01658
G1 X80.935 Y85.226 E.60488
G1 X80.935 Y84.69 E.01658
G1 X95.31 Y99.065 E.62833
M73 P35 R12
G1 X95.846 Y99.065 E.01658
G1 X80.935 Y84.154 E.65177
G1 X80.935 Y83.617 E.01658
G1 X96.383 Y99.065 E.67522
G1 X96.919 Y99.065 E.01658
G1 X80.935 Y83.081 E.69867
G1 X80.935 Y82.544 E.01658
G1 X97.456 Y99.065 E.72211
G1 X97.992 Y99.065 E.01658
G1 X80.935 Y82.008 E.74556
G1 X80.935 Y81.472 E.01658
G1 X98.528 Y99.065 E.76901
G1 X99.065 Y99.065 E.01657
G1 X80.936 Y80.935 E.79244
G1 X81.472 Y80.935 E.01658
G1 X99.065 Y98.528 E.76899
G1 X99.065 Y97.992 E.01658
G1 X82.008 Y80.935 E.74555
G1 X82.545 Y80.935 E.01658
G1 X99.065 Y97.455 E.7221
G1 X99.065 Y96.919 E.01658
G1 X83.081 Y80.935 E.69865
G1 X83.618 Y80.935 E.01658
G1 X99.065 Y96.382 E.67521
G1 X99.065 Y95.846 E.01658
G1 X84.154 Y80.935 E.65176
G1 X84.69 Y80.935 E.01658
G1 X99.065 Y95.31 E.62831
G1 X99.065 Y94.773 E.01658
G1 X85.227 Y80.935 E.60486
G1 X85.763 Y80.935 E.01658
G1 X99.065 Y94.237 E.58142
G1 X99.065 Y93.7 E.01658
G1 X86.3 Y80.935 E.55797
G1 X86.836 Y80.935 E.01658
G1 X99.065 Y93.164 E.53452
G1 X99.065 Y92.628 E.01658
G1 X87.372 Y80.935 E.51108
G1 X87.909 Y80.935 E.01658
G1 X99.065 Y92.091 E.48763
G1 X99.065 Y91.555 E.01658
G1 X88.445 Y80.935 E.46418
G1 X88.982 Y80.935 E.01658
G1 X99.065 Y91.018 E.44074
G1 X99.065 Y90.482 E.01658
G1 X89.518 Y80.935 E.41729
G1 X90.054 Y80.935 E.01658
G1 X99.065 Y89.946 E.39384
G1 X99.065 Y89.409 E.01658
G1 X90.591 Y80.935 E.3704
G1 X91.127 Y80.935 E.01658
G1 X99.065 Y88.873 E.34695
G1 X99.065 Y88.336 E.01658
G1 X91.664 Y80.935 E.3235
G1 X92.2 Y80.935 E.01658
G1 X99.065 Y87.8 E.30006
G1 X99.065 Y87.263 E.01658
G1 X92.737 Y80.935 E.27661
G1 X93.273 Y80.935 E.01658
G1 X99.065 Y86.727 E.25316
G1 X99.065 Y86.191 E.01658
G1 X93.809 Y80.935 E.22971
G1 X94.346 Y80.935 E.01658
G1 X99.065 Y85.654 E.20627
G1 X99.065 Y85.118 E.01658
G1 X94.882 Y80.935 E.18282
G1 X95.419 Y80.935 E.01658
G1 X99.065 Y84.581 E.15937
G1 X99.065 Y84.045 E.01658
G1 X95.955 Y80.935 E.13593
G1 X96.491 Y80.935 E.01658
G1 X99.065 Y83.509 E.11248
G1 X99.065 Y82.972 E.01658
G1 X97.028 Y80.935 E.08903
G1 X97.564 Y80.935 E.01658
G1 X99.065 Y82.436 E.06559
G1 X99.065 Y81.899 E.01658
G1 X98.101 Y80.935 E.04214
G1 X98.637 Y80.935 E.01658
G1 X99.234 Y81.533 E.02611
; CHANGE_LAYER
; Z_HEIGHT: 0.8
; LAYER_HEIGHT: 0.2
; WIPE_START
G1 F15000
G1 X98.637 Y80.935 E-.321
G1 X98.101 Y80.935 E-.20384
G1 X98.538 Y81.373 E-.23517
; WIPE_END
G1 E-.04 F1800
; layer num/total_layer_count: 4/100
; update layer progress
M73 L4
M991 S0 P3 ;notify layer change
; OBJECT_ID: 15
M204 S10000
G17
G3 Z1 I-1.216 J.058 P1  F42000
G1 X99.398 Y99.398 Z1
G1 Z.8
G1 E.8 F1800
; FEATURE: Inner wall
; LINE_WIDTH: 0.45
G1 F3685
M204 S6000
G1 X80.602 Y99.398 E.62349
G1 X80.602 Y80.602 E.62349
G1 X99.398 Y80.602 E.62349
G1 X99.398 Y99.338 E.6215
M204 S250
G1 X99.79 Y99.79 F42000
; FEATURE: Outer wall
; LINE_WIDTH: 0.42
G1 F3685
M204 S5000
G1 X80.21 Y99.79 E.60164
G1 X80.21 Y80.21 E.60164
G1 X99.79 Y80.21 E.60164
G1 X99.79 Y99.73 E.5998
; WIPE_START
G1 F12000
M204 S6000
G1 X97.79 Y99.736 E-.76
; WIPE_END
G1 E-.04 F1800
M204 S10000
G17
G3 Z1.2 I1.217 J0 P1  F42000
;===================== date: 20250206 =====================

; don't support timelapse gcode in spiral_mode and by object sequence for I3 structure printer
; SKIPPABLE_START
; SKIPTYPE: timelapse
M622.1 S1 ; for prev firmware, default turned on
M1002 judge_flag timelapse_record_flag
M622 J1
G92 E0
G1 Z1.2
G1 X0 Y90 F18000 ; move to safe pos
G1 X-13.0 F3000 ; move to safe pos
M400
M1004 S5 P1  ; external shutter
M400 P300
M971 S11 C11 O0
G92 E0
G1 X0 F18000
M623

; SKIPTYPE: head_wrap_detect
M622.1 S1
M1002 judge_flag g39_3rd_layer_detect_flag
M622 J1
    ; enable nozzle clog detect at 3rd layer
    


    M622.1 S1
    M1002 judge_flag g39_detection_flag
    M622 J1
      
        M622.1 S0
        M1002 judge_flag g39_mass_exceed_flag
        M622 J1
        
            G392 S0
            M400
            G90
            M83
            M204 S5000
            G0 Z1.2 F4000
            G39.3 S1
            G0 Z1.2 F4000
            G392 S0
          
        M623
    
    M623
M623
; SKIPPABLE_END




G1 X99.05 Y85.326 F42000
G1 Z.8
G1 E.8 F1800
; FEATURE: Sparse infill
; LINE_WIDTH: 0.45
G1 F3685
M204 S6000
G1 X99.05 Y83.698 E.05401
G1 X96.302 Y80.95 E.12889
G1 X99.05 Y80.95 E.09114
G1 X80.95 Y99.05 E.84908
G1 X80.95 Y96.302 E.09114
G1 X83.698 Y99.05 E.12889
G1 X88.626 Y99.05 E.16349
G1 X99.05 Y88.626 E.48898
G1 X99.05 Y91.374 E.09114
G1 X88.626 Y80.95 E.48898
G1 X91.374 Y80.95 E.09114
G1 X80.95 Y91.374 E.48898
G1 X80.95 Y88.626 E.09114
G1 X91.374 Y99.05 E.48898
G1 X96.302 Y99.05 E.16349
G1 X99.05 Y96.302 E.12889
G1 X99.05 Y99.05 E.09114
G1 X80.95 Y80.95 E.84908
G1 X83.698 Y80.95 E.09114
G1 X80.95 Y83.698 E.12889
G1 X80.95 Y85.326 E.05401
; CHANGE_LAYER
; Z_HEIGHT: 1
; LAYER_HEIGHT: 0.2
; WIPE_START
G1 F15476.087
G1 X80.95 Y83.698 E-.61876
G1 X81.213 Y83.435 E-.14124
; WIPE_END
G1 E-.04 F1800
; layer num/total_layer_count: 5/100
; update layer progress
M73 L5
M991 S0 P4 ;notify layer change
; OBJECT_ID: 15
M204 S10000
G17
G3 Z1.2 I-.803 J.915 P1  F42000
G1 X99.398 Y99.398 Z1.2
G1 Z1
G1 E.8 F1800
; FEATURE: Inner wall
G1 F3673
M204 S6000
G1 X80.602 Y99.398 E.62349
G1 X80.602 Y80.602 E.62349
G1 X99.398 Y80.602 E.62349
G1 X99.398 Y99.338 E.6215
M204 S250
G1 X99.79 Y99.79 F42000
; FEATURE: Outer wall
; LINE_WIDTH: 0.42
G1 F3673
M204 S5000
G1 X80.21 Y99.79 E.60164
G1 X80.21 Y80.21 E.60164
G1 X99.79 Y80.21 E.60164
G1 X99.79 Y99.73 E.5998
; WIPE_START
M73 P36 R12
G1 F12000
M204 S6000
G1 X97.79 Y99.736 E-.76
; WIPE_END
G1 E-.04 F1800
M204 S10000
G17
G3 Z1.4 I1.217 J0 P1  F42000
;===================== date: 20250206 =====================

; don't support timelapse gcode in spiral_mode and by object sequence for I3 structure printer
; SKIPPABLE_START
; SKIPTYPE: timelapse
M622.1 S1 ; for prev firmware, default turned on
M1002 judge_flag timelapse_record_flag
M622 J1
G92 E0
G1 Z1.4
G1 X0 Y90 F18000 ; move to safe pos
G1 X-13.0 F3000 ; move to safe pos
M400
M1004 S5 P1  ; external shutter
M400 P300
M971 S11 C11 O0
G92 E0
G1 X0 F18000
M623

; SKIPTYPE: head_wrap_detect
M622.1 S1
M1002 judge_flag g39_3rd_layer_detect_flag
M622 J1
    ; enable nozzle clog detect at 3rd layer
    


    M622.1 S1
    M1002 judge_flag g39_detection_flag
    M622 J1
      
        M622.1 S0
        M1002 judge_flag g39_mass_exceed_flag
        M622 J1
        
            G392 S0
            M400
            G90
            M83
            M204 S5000
            G0 Z1.4 F4000
            G39.3 S1
            G0 Z1.4 F4000
            G392 S0
          
        M623
    
    M623
M623
; SKIPPABLE_END




G1 X80.95 Y85.326 F42000
G1 Z1
G1 E.8 F1800
; FEATURE: Sparse infill
; LINE_WIDTH: 0.45
G1 F3673
M204 S6000
G1 X80.95 Y83.698 E.05401
G1 X83.698 Y80.95 E.12889
G1 X80.95 Y80.95 E.09114
G1 X99.05 Y99.05 E.84908
G1 X99.05 Y96.302 E.09114
G1 X96.302 Y99.05 E.12889
G1 X91.374 Y99.05 E.16349
G1 X80.95 Y88.626 E.48898
G1 X80.95 Y91.374 E.09114
G1 X91.374 Y80.95 E.48898
G1 X88.626 Y80.95 E.09114
G1 X99.05 Y91.374 E.48898
G1 X99.05 Y88.626 E.09114
G1 X88.626 Y99.05 E.48898
G1 X83.698 Y99.05 E.16349
M73 P36 R11
G1 X80.95 Y96.302 E.12889
G1 X80.95 Y99.05 E.09114
G1 X99.05 Y80.95 E.84908
G1 X96.302 Y80.95 E.09114
G1 X99.05 Y83.698 E.12889
G1 X99.05 Y85.326 E.05401
; CHANGE_LAYER
; Z_HEIGHT: 1.2
; LAYER_HEIGHT: 0.2
; WIPE_START
G1 F15476.087
G1 X99.05 Y83.698 E-.61876
G1 X98.787 Y83.435 E-.14124
; WIPE_END
G1 E-.04 F1800
; layer num/total_layer_count: 6/100
; update layer progress
M73 L6
M991 S0 P5 ;notify layer change
; OBJECT_ID: 15
M204 S10000
G17
G3 Z1.4 I-1.216 J.047 P1  F42000
G1 X99.398 Y99.398 Z1.4
G1 Z1.2
G1 E.8 F1800
; FEATURE: Inner wall
G1 F3683
M204 S6000
G1 X80.602 Y99.398 E.62349
G1 X80.602 Y80.602 E.62349
G1 X99.398 Y80.602 E.62349
G1 X99.398 Y99.338 E.6215
M204 S250
G1 X99.79 Y99.79 F42000
; FEATURE: Outer wall
; LINE_WIDTH: 0.42
G1 F3683
M204 S5000
G1 X80.21 Y99.79 E.60164
G1 X80.21 Y80.21 E.60164
G1 X99.79 Y80.21 E.60164
G1 X99.79 Y99.73 E.5998
; WIPE_START
G1 F12000
M204 S6000
G1 X97.79 Y99.736 E-.76
; WIPE_END
G1 E-.04 F1800
M204 S10000
G17
G3 Z1.6 I1.217 J0 P1  F42000
;===================== date: 20250206 =====================

; don't support timelapse gcode in spiral_mode and by object sequence for I3 structure printer
; SKIPPABLE_START
; SKIPTYPE: timelapse
M622.1 S1 ; for prev firmware, default turned on
M1002 judge_flag timelapse_record_flag
M622 J1
G92 E0
G1 Z1.6
G1 X0 Y90 F18000 ; move to safe pos
G1 X-13.0 F3000 ; move to safe pos
M400
M1004 S5 P1  ; external shutter
M400 P300
M971 S11 C11 O0
G92 E0
G1 X0 F18000
M623

; SKIPTYPE: head_wrap_detect
M622.1 S1
M1002 judge_flag g39_3rd_layer_detect_flag
M622 J1
    ; enable nozzle clog detect at 3rd layer
    


    M622.1 S1
    M1002 judge_flag g39_detection_flag
    M622 J1
      
        M622.1 S0
        M1002 judge_flag g39_mass_exceed_flag
        M622 J1
        
            G392 S0
            M400
            G90
            M83
            M204 S5000
            G0 Z1.6 F4000
            G39.3 S1
            G0 Z1.6 F4000
            G392 S0
          
        M623
    
    M623
M623
; SKIPPABLE_END




G1 X99.05 Y85.326 F42000
G1 Z1.2
G1 E.8 F1800
; FEATURE: Sparse infill
; LINE_WIDTH: 0.45
G1 F3683
M204 S6000
G1 X99.05 Y83.698 E.05401
G1 X96.302 Y80.95 E.12889
G1 X99.05 Y80.95 E.09114
G1 X80.95 Y99.05 E.84908
G1 X80.95 Y96.302 E.09114
G1 X83.698 Y99.05 E.12889
G1 X88.626 Y99.05 E.16349
G1 X99.05 Y88.626 E.48898
G1 X99.05 Y91.374 E.09114
G1 X88.626 Y80.95 E.48898
G1 X91.374 Y80.95 E.09114
G1 X80.95 Y91.374 E.48898
G1 X80.95 Y88.626 E.09114
G1 X91.374 Y99.05 E.48898
G1 X96.302 Y99.05 E.16349
G1 X99.05 Y96.302 E.12889
G1 X99.05 Y99.05 E.09114
G1 X80.95 Y80.95 E.84908
G1 X83.698 Y80.95 E.09114
G1 X80.95 Y83.698 E.12889
G1 X80.95 Y85.326 E.05401
; CHANGE_LAYER
; Z_HEIGHT: 1.4
; LAYER_HEIGHT: 0.2
; WIPE_START
G1 F15476.087
G1 X80.95 Y83.698 E-.61876
M73 P37 R11
G1 X81.213 Y83.435 E-.14124
; WIPE_END
G1 E-.04 F1800
; layer num/total_layer_count: 7/100
; update layer progress
M73 L7
M991 S0 P6 ;notify layer change
; OBJECT_ID: 15
M204 S10000
G17
G3 Z1.6 I-.803 J.915 P1  F42000
G1 X99.398 Y99.398 Z1.6
G1 Z1.4
G1 E.8 F1800
; FEATURE: Inner wall
G1 F3673
M204 S6000
G1 X80.602 Y99.398 E.62349
G1 X80.602 Y80.602 E.62349
G1 X99.398 Y80.602 E.62349
G1 X99.398 Y99.338 E.6215
M204 S250
G1 X99.79 Y99.79 F42000
; FEATURE: Outer wall
; LINE_WIDTH: 0.42
G1 F3673
M204 S5000
G1 X80.21 Y99.79 E.60164
G1 X80.21 Y80.21 E.60164
G1 X99.79 Y80.21 E.60164
G1 X99.79 Y99.73 E.5998
; WIPE_START
G1 F12000
M204 S6000
G1 X97.79 Y99.736 E-.76
; WIPE_END
G1 E-.04 F1800
M204 S10000
G17
G3 Z1.8 I1.217 J0 P1  F42000
;===================== date: 20250206 =====================

; don't support timelapse gcode in spiral_mode and by object sequence for I3 structure printer
; SKIPPABLE_START
; SKIPTYPE: timelapse
M622.1 S1 ; for prev firmware, default turned on
M1002 judge_flag timelapse_record_flag
M622 J1
G92 E0
G1 Z1.8
G1 X0 Y90 F18000 ; move to safe pos
G1 X-13.0 F3000 ; move to safe pos
M400
M1004 S5 P1  ; external shutter
M400 P300
M971 S11 C11 O0
G92 E0
G1 X0 F18000
M623

; SKIPTYPE: head_wrap_detect
M622.1 S1
M1002 judge_flag g39_3rd_layer_detect_flag
M622 J1
    ; enable nozzle clog detect at 3rd layer
    


    M622.1 S1
    M1002 judge_flag g39_detection_flag
    M622 J1
      
        M622.1 S0
        M1002 judge_flag g39_mass_exceed_flag
        M622 J1
        
            G392 S0
            M400
            G90
            M83
            M204 S5000
            G0 Z1.8 F4000
            G39.3 S1
            G0 Z1.8 F4000
            G392 S0
          
        M623
    
    M623
M623
; SKIPPABLE_END




G1 X80.95 Y85.326 F42000
G1 Z1.4
G1 E.8 F1800
; FEATURE: Sparse infill
; LINE_WIDTH: 0.45
G1 F3673
M204 S6000
G1 X80.95 Y83.698 E.05401
G1 X83.698 Y80.95 E.12889
G1 X80.95 Y80.95 E.09114
G1 X99.05 Y99.05 E.84908
G1 X99.05 Y96.302 E.09114
G1 X96.302 Y99.05 E.12889
G1 X91.374 Y99.05 E.16349
G1 X80.95 Y88.626 E.48898
G1 X80.95 Y91.374 E.09114
G1 X91.374 Y80.95 E.48898
G1 X88.626 Y80.95 E.09114
G1 X99.05 Y91.374 E.48898
G1 X99.05 Y88.626 E.09114
G1 X88.626 Y99.05 E.48898
G1 X83.698 Y99.05 E.16349
G1 X80.95 Y96.302 E.12889
G1 X80.95 Y99.05 E.09114
G1 X99.05 Y80.95 E.84908
G1 X96.302 Y80.95 E.09114
G1 X99.05 Y83.698 E.12889
G1 X99.05 Y85.326 E.05401
; CHANGE_LAYER
; Z_HEIGHT: 1.6
; LAYER_HEIGHT: 0.2
; WIPE_START
G1 F15476.087
G1 X99.05 Y83.698 E-.61876
G1 X98.787 Y83.435 E-.14124
; WIPE_END
G1 E-.04 F1800
; layer num/total_layer_count: 8/100
; update layer progress
M73 L8
M991 S0 P7 ;notify layer change
; OBJECT_ID: 15
M204 S10000
G17
G3 Z1.8 I-1.216 J.047 P1  F42000
G1 X99.398 Y99.398 Z1.8
G1 Z1.6
G1 E.8 F1800
; FEATURE: Inner wall
G1 F3683
M204 S6000
G1 X80.602 Y99.398 E.62349
G1 X80.602 Y80.602 E.62349
G1 X99.398 Y80.602 E.62349
G1 X99.398 Y99.338 E.6215
M204 S250
G1 X99.79 Y99.79 F42000
; FEATURE: Outer wall
; LINE_WIDTH: 0.42
G1 F3683
M204 S5000
G1 X80.21 Y99.79 E.60164
G1 X80.21 Y80.21 E.60164
G1 X99.79 Y80.21 E.60164
G1 X99.79 Y99.73 E.5998
; WIPE_START
G1 F12000
M204 S6000
G1 X97.79 Y99.736 E-.76
; WIPE_END
G1 E-.04 F1800
M204 S10000
G17
G3 Z2 I1.217 J0 P1  F42000
;===================== date: 20250206 =====================

; don't support timelapse gcode in spiral_mode and by object sequence for I3 structure printer
; SKIPPABLE_START
; SKIPTYPE: timelapse
M622.1 S1 ; for prev firmware, default turned on
M1002 judge_flag timelapse_record_flag
M622 J1
G92 E0
G1 Z2
G1 X0 Y90 F18000 ; move to safe pos
G1 X-13.0 F3000 ; move to safe pos
M400
M1004 S5 P1  ; external shutter
M400 P300
M971 S11 C11 O0
G92 E0
G1 X0 F18000
M623

; SKIPTYPE: head_wrap_detect
M622.1 S1
M1002 judge_flag g39_3rd_layer_detect_flag
M622 J1
    ; enable nozzle clog detect at 3rd layer
    


    M622.1 S1
    M1002 judge_flag g39_detection_flag
    M622 J1
      
        M622.1 S0
        M1002 judge_flag g39_mass_exceed_flag
        M622 J1
        
            G392 S0
            M400
            G90
            M83
            M204 S5000
            G0 Z2 F4000
            G39.3 S1
            G0 Z2 F4000
            G392 S0
          
        M623
    
    M623
M623
; SKIPPABLE_END




G1 X99.05 Y85.326 F42000
G1 Z1.6
G1 E.8 F1800
; FEATURE: Sparse infill
; LINE_WIDTH: 0.45
G1 F3683
M204 S6000
G1 X99.05 Y83.698 E.05401
G1 X96.302 Y80.95 E.12889
G1 X99.05 Y80.95 E.09114
G1 X80.95 Y99.05 E.84908
M73 P38 R11
G1 X80.95 Y96.302 E.09114
G1 X83.698 Y99.05 E.12889
G1 X88.626 Y99.05 E.16349
G1 X99.05 Y88.626 E.48898
G1 X99.05 Y91.374 E.09114
G1 X88.626 Y80.95 E.48898
G1 X91.374 Y80.95 E.09114
G1 X80.95 Y91.374 E.48898
G1 X80.95 Y88.626 E.09114
G1 X91.374 Y99.05 E.48898
G1 X96.302 Y99.05 E.16349
G1 X99.05 Y96.302 E.12889
G1 X99.05 Y99.05 E.09114
G1 X80.95 Y80.95 E.84908
G1 X83.698 Y80.95 E.09114
G1 X80.95 Y83.698 E.12889
G1 X80.95 Y85.326 E.05401
; CHANGE_LAYER
; Z_HEIGHT: 1.8
; LAYER_HEIGHT: 0.2
; WIPE_START
G1 F15476.087
G1 X80.95 Y83.698 E-.61876
G1 X81.213 Y83.435 E-.14124
; WIPE_END
G1 E-.04 F1800
; layer num/total_layer_count: 9/100
; update layer progress
M73 L9
M991 S0 P8 ;notify layer change
; OBJECT_ID: 15
M204 S10000
G17
G3 Z2 I-.803 J.915 P1  F42000
G1 X99.398 Y99.398 Z2
G1 Z1.8
G1 E.8 F1800
; FEATURE: Inner wall
G1 F3673
M204 S6000
G1 X80.602 Y99.398 E.62349
G1 X80.602 Y80.602 E.62349
G1 X99.398 Y80.602 E.62349
G1 X99.398 Y99.338 E.6215
M204 S250
G1 X99.79 Y99.79 F42000
; FEATURE: Outer wall
; LINE_WIDTH: 0.42
G1 F3673
M204 S5000
G1 X80.21 Y99.79 E.60164
G1 X80.21 Y80.21 E.60164
G1 X99.79 Y80.21 E.60164
G1 X99.79 Y99.73 E.5998
; WIPE_START
G1 F12000
M204 S6000
G1 X97.79 Y99.736 E-.76
; WIPE_END
G1 E-.04 F1800
M204 S10000
G17
G3 Z2.2 I1.217 J0 P1  F42000
;===================== date: 20250206 =====================

; don't support timelapse gcode in spiral_mode and by object sequence for I3 structure printer
; SKIPPABLE_START
; SKIPTYPE: timelapse
M622.1 S1 ; for prev firmware, default turned on
M1002 judge_flag timelapse_record_flag
M622 J1
G92 E0
G1 Z2.2
G1 X0 Y90 F18000 ; move to safe pos
G1 X-13.0 F3000 ; move to safe pos
M400
M1004 S5 P1  ; external shutter
M400 P300
M971 S11 C11 O0
G92 E0
G1 X0 F18000
M623

; SKIPTYPE: head_wrap_detect
M622.1 S1
M1002 judge_flag g39_3rd_layer_detect_flag
M622 J1
    ; enable nozzle clog detect at 3rd layer
    


    M622.1 S1
    M1002 judge_flag g39_detection_flag
    M622 J1
      
        M622.1 S0
        M1002 judge_flag g39_mass_exceed_flag
        M622 J1
        
            G392 S0
            M400
            G90
            M83
            M204 S5000
            G0 Z2.2 F4000
            G39.3 S1
            G0 Z2.2 F4000
            G392 S0
          
        M623
    
    M623
M623
; SKIPPABLE_END




G1 X80.95 Y85.326 F42000
G1 Z1.8
G1 E.8 F1800
; FEATURE: Sparse infill
; LINE_WIDTH: 0.45
G1 F3673
M204 S6000
G1 X80.95 Y83.698 E.05401
G1 X83.698 Y80.95 E.12889
G1 X80.95 Y80.95 E.09114
G1 X99.05 Y99.05 E.84908
G1 X99.05 Y96.302 E.09114
G1 X96.302 Y99.05 E.12889
G1 X91.374 Y99.05 E.16349
G1 X80.95 Y88.626 E.48898
G1 X80.95 Y91.374 E.09114
G1 X91.374 Y80.95 E.48898
G1 X88.626 Y80.95 E.09114
G1 X99.05 Y91.374 E.48898
G1 X99.05 Y88.626 E.09114
G1 X88.626 Y99.05 E.48898
G1 X83.698 Y99.05 E.16349
G1 X80.95 Y96.302 E.12889
G1 X80.95 Y99.05 E.09114
G1 X99.05 Y80.95 E.84908
G1 X96.302 Y80.95 E.09114
G1 X99.05 Y83.698 E.12889
G1 X99.05 Y85.326 E.05401
; CHANGE_LAYER
; Z_HEIGHT: 2
; LAYER_HEIGHT: 0.2
; WIPE_START
G1 F15476.087
G1 X99.05 Y83.698 E-.61876
G1 X98.787 Y83.435 E-.14124
; WIPE_END
G1 E-.04 F1800
; layer num/total_layer_count: 10/100
; update layer progress
M73 L10
M991 S0 P9 ;notify layer change
; OBJECT_ID: 15
M204 S10000
G17
G3 Z2.2 I-1.216 J.047 P1  F42000
G1 X99.398 Y99.398 Z2.2
G1 Z2
G1 E.8 F1800
; FEATURE: Inner wall
G1 F3683
M204 S6000
G1 X80.602 Y99.398 E.62349
G1 X80.602 Y80.602 E.62349
G1 X99.398 Y80.602 E.62349
G1 X99.398 Y99.338 E.6215
M204 S250
G1 X99.79 Y99.79 F42000
; FEATURE: Outer wall
; LINE_WIDTH: 0.42
G1 F3683
M204 S5000
G1 X80.21 Y99.79 E.60164
G1 X80.21 Y80.21 E.60164
M73 P39 R11
G1 X99.79 Y80.21 E.60164
G1 X99.79 Y99.73 E.5998
; WIPE_START
G1 F12000
M204 S6000
G1 X97.79 Y99.736 E-.76
; WIPE_END
G1 E-.04 F1800
M204 S10000
G17
G3 Z2.4 I1.217 J0 P1  F42000
;===================== date: 20250206 =====================

; don't support timelapse gcode in spiral_mode and by object sequence for I3 structure printer
; SKIPPABLE_START
; SKIPTYPE: timelapse
M622.1 S1 ; for prev firmware, default turned on
M1002 judge_flag timelapse_record_flag
M622 J1
G92 E0
G1 Z2.4
G1 X0 Y90 F18000 ; move to safe pos
G1 X-13.0 F3000 ; move to safe pos
M400
M1004 S5 P1  ; external shutter
M400 P300
M971 S11 C11 O0
G92 E0
G1 X0 F18000
M623

; SKIPTYPE: head_wrap_detect
M622.1 S1
M1002 judge_flag g39_3rd_layer_detect_flag
M622 J1
    ; enable nozzle clog detect at 3rd layer
    


    M622.1 S1
    M1002 judge_flag g39_detection_flag
    M622 J1
      
        M622.1 S0
        M1002 judge_flag g39_mass_exceed_flag
        M622 J1
        
            G392 S0
            M400
            G90
            M83
            M204 S5000
            G0 Z2.4 F4000
            G39.3 S1
            G0 Z2.4 F4000
            G392 S0
          
        M623
    
    M623
M623
; SKIPPABLE_END




G1 X99.05 Y85.326 F42000
G1 Z2
G1 E.8 F1800
; FEATURE: Sparse infill
; LINE_WIDTH: 0.45
G1 F3683
M204 S6000
G1 X99.05 Y83.698 E.05401
G1 X96.302 Y80.95 E.12889
G1 X99.05 Y80.95 E.09114
G1 X80.95 Y99.05 E.84908
G1 X80.95 Y96.302 E.09114
G1 X83.698 Y99.05 E.12889
G1 X88.626 Y99.05 E.16349
G1 X99.05 Y88.626 E.48898
G1 X99.05 Y91.374 E.09114
G1 X88.626 Y80.95 E.48898
G1 X91.374 Y80.95 E.09114
G1 X80.95 Y91.374 E.48898
G1 X80.95 Y88.626 E.09114
G1 X91.374 Y99.05 E.48898
G1 X96.302 Y99.05 E.16349
G1 X99.05 Y96.302 E.12889
G1 X99.05 Y99.05 E.09114
G1 X80.95 Y80.95 E.84908
G1 X83.698 Y80.95 E.09114
G1 X80.95 Y83.698 E.12889
G1 X80.95 Y85.326 E.05401
; CHANGE_LAYER
; Z_HEIGHT: 2.2
; LAYER_HEIGHT: 0.2
; WIPE_START
G1 F15476.087
G1 X80.95 Y83.698 E-.61876
G1 X81.213 Y83.435 E-.14124
; WIPE_END
G1 E-.04 F1800
; layer num/total_layer_count: 11/100
; update layer progress
M73 L11
M991 S0 P10 ;notify layer change
; OBJECT_ID: 15
M204 S10000
G17
G3 Z2.4 I-.803 J.915 P1  F42000
G1 X99.398 Y99.398 Z2.4
G1 Z2.2
G1 E.8 F1800
; FEATURE: Inner wall
G1 F3673
M204 S6000
G1 X80.602 Y99.398 E.62349
G1 X80.602 Y80.602 E.62349
G1 X99.398 Y80.602 E.62349
G1 X99.398 Y99.338 E.6215
M204 S250
G1 X99.79 Y99.79 F42000
; FEATURE: Outer wall
; LINE_WIDTH: 0.42
G1 F3673
M204 S5000
G1 X80.21 Y99.79 E.60164
G1 X80.21 Y80.21 E.60164
G1 X99.79 Y80.21 E.60164
G1 X99.79 Y99.73 E.5998
; WIPE_START
G1 F12000
M204 S6000
G1 X97.79 Y99.736 E-.76
; WIPE_END
G1 E-.04 F1800
M204 S10000
G17
G3 Z2.6 I1.217 J0 P1  F42000
;===================== date: 20250206 =====================

; don't support timelapse gcode in spiral_mode and by object sequence for I3 structure printer
; SKIPPABLE_START
; SKIPTYPE: timelapse
M622.1 S1 ; for prev firmware, default turned on
M1002 judge_flag timelapse_record_flag
M622 J1
G92 E0
G1 Z2.6
G1 X0 Y90 F18000 ; move to safe pos
G1 X-13.0 F3000 ; move to safe pos
M400
M1004 S5 P1  ; external shutter
M400 P300
M971 S11 C11 O0
G92 E0
G1 X0 F18000
M623

; SKIPTYPE: head_wrap_detect
M622.1 S1
M1002 judge_flag g39_3rd_layer_detect_flag
M622 J1
    ; enable nozzle clog detect at 3rd layer
    


    M622.1 S1
    M1002 judge_flag g39_detection_flag
    M622 J1
      
        M622.1 S0
        M1002 judge_flag g39_mass_exceed_flag
        M622 J1
        
            G392 S0
            M400
            G90
            M83
            M204 S5000
            G0 Z2.6 F4000
            G39.3 S1
            G0 Z2.6 F4000
            G392 S0
          
        M623
    
    M623
M623
; SKIPPABLE_END




G1 X80.95 Y85.326 F42000
G1 Z2.2
G1 E.8 F1800
; FEATURE: Sparse infill
; LINE_WIDTH: 0.45
G1 F3673
M204 S6000
G1 X80.95 Y83.698 E.05401
G1 X83.698 Y80.95 E.12889
G1 X80.95 Y80.95 E.09114
G1 X99.05 Y99.05 E.84908
G1 X99.05 Y96.302 E.09114
G1 X96.302 Y99.05 E.12889
G1 X91.374 Y99.05 E.16349
G1 X80.95 Y88.626 E.48898
G1 X80.95 Y91.374 E.09114
G1 X91.374 Y80.95 E.48898
G1 X88.626 Y80.95 E.09114
G1 X99.05 Y91.374 E.48898
G1 X99.05 Y88.626 E.09114
G1 X88.626 Y99.05 E.48898
G1 X83.698 Y99.05 E.16349
G1 X80.95 Y96.302 E.12889
G1 X80.95 Y99.05 E.09114
G1 X99.05 Y80.95 E.84908
G1 X96.302 Y80.95 E.09114
G1 X99.05 Y83.698 E.12889
G1 X99.05 Y85.326 E.05401
; CHANGE_LAYER
; Z_HEIGHT: 2.4
; LAYER_HEIGHT: 0.2
; WIPE_START
G1 F15476.087
G1 X99.05 Y83.698 E-.61876
G1 X98.787 Y83.435 E-.14124
; WIPE_END
G1 E-.04 F1800
; layer num/total_layer_count: 12/100
; update layer progress
M73 L12
M991 S0 P11 ;notify layer change
; OBJECT_ID: 15
M204 S10000
G17
G3 Z2.6 I-1.216 J.047 P1  F42000
G1 X99.398 Y99.398 Z2.6
G1 Z2.4
M73 P40 R11
G1 E.8 F1800
; FEATURE: Inner wall
G1 F3683
M204 S6000
G1 X80.602 Y99.398 E.62349
G1 X80.602 Y80.602 E.62349
G1 X99.398 Y80.602 E.62349
G1 X99.398 Y99.338 E.6215
M204 S250
G1 X99.79 Y99.79 F42000
; FEATURE: Outer wall
; LINE_WIDTH: 0.42
G1 F3683
M204 S5000
G1 X80.21 Y99.79 E.60164
G1 X80.21 Y80.21 E.60164
G1 X99.79 Y80.21 E.60164
G1 X99.79 Y99.73 E.5998
; WIPE_START
G1 F12000
M204 S6000
G1 X97.79 Y99.736 E-.76
; WIPE_END
G1 E-.04 F1800
M204 S10000
G17
G3 Z2.8 I1.217 J0 P1  F42000
;===================== date: 20250206 =====================

; don't support timelapse gcode in spiral_mode and by object sequence for I3 structure printer
; SKIPPABLE_START
; SKIPTYPE: timelapse
M622.1 S1 ; for prev firmware, default turned on
M1002 judge_flag timelapse_record_flag
M622 J1
G92 E0
G1 Z2.8
G1 X0 Y90 F18000 ; move to safe pos
G1 X-13.0 F3000 ; move to safe pos
M400
M1004 S5 P1  ; external shutter
M400 P300
M971 S11 C11 O0
G92 E0
G1 X0 F18000
M623

; SKIPTYPE: head_wrap_detect
M622.1 S1
M1002 judge_flag g39_3rd_layer_detect_flag
M622 J1
    ; enable nozzle clog detect at 3rd layer
    


    M622.1 S1
    M1002 judge_flag g39_detection_flag
    M622 J1
      
        M622.1 S0
        M1002 judge_flag g39_mass_exceed_flag
        M622 J1
        
            G392 S0
            M400
            G90
            M83
            M204 S5000
            G0 Z2.8 F4000
            G39.3 S1
            G0 Z2.8 F4000
            G392 S0
          
        M623
    
    M623
M623
; SKIPPABLE_END




G1 X99.05 Y85.326 F42000
G1 Z2.4
G1 E.8 F1800
; FEATURE: Sparse infill
; LINE_WIDTH: 0.45
G1 F3683
M204 S6000
G1 X99.05 Y83.698 E.05401
G1 X96.302 Y80.95 E.12889
G1 X99.05 Y80.95 E.09114
G1 X80.95 Y99.05 E.84908
G1 X80.95 Y96.302 E.09114
G1 X83.698 Y99.05 E.12889
G1 X88.626 Y99.05 E.16349
G1 X99.05 Y88.626 E.48898
G1 X99.05 Y91.374 E.09114
G1 X88.626 Y80.95 E.48898
G1 X91.374 Y80.95 E.09114
G1 X80.95 Y91.374 E.48898
G1 X80.95 Y88.626 E.09114
G1 X91.374 Y99.05 E.48898
G1 X96.302 Y99.05 E.16349
G1 X99.05 Y96.302 E.12889
G1 X99.05 Y99.05 E.09114
G1 X80.95 Y80.95 E.84908
G1 X83.698 Y80.95 E.09114
G1 X80.95 Y83.698 E.12889
G1 X80.95 Y85.326 E.05401
; CHANGE_LAYER
; Z_HEIGHT: 2.6
; LAYER_HEIGHT: 0.2
; WIPE_START
G1 F15476.087
G1 X80.95 Y83.698 E-.61876
G1 X81.213 Y83.435 E-.14124
; WIPE_END
G1 E-.04 F1800
; layer num/total_layer_count: 13/100
; update layer progress
M73 L13
M991 S0 P12 ;notify layer change
; OBJECT_ID: 15
M204 S10000
G17
G3 Z2.8 I-.803 J.915 P1  F42000
G1 X99.398 Y99.398 Z2.8
G1 Z2.6
G1 E.8 F1800
; FEATURE: Inner wall
G1 F3673
M204 S6000
G1 X80.602 Y99.398 E.62349
G1 X80.602 Y80.602 E.62349
G1 X99.398 Y80.602 E.62349
G1 X99.398 Y99.338 E.6215
M204 S250
G1 X99.79 Y99.79 F42000
; FEATURE: Outer wall
; LINE_WIDTH: 0.42
G1 F3673
M204 S5000
G1 X80.21 Y99.79 E.60164
G1 X80.21 Y80.21 E.60164
G1 X99.79 Y80.21 E.60164
G1 X99.79 Y99.73 E.5998
; WIPE_START
G1 F12000
M204 S6000
G1 X97.79 Y99.736 E-.76
; WIPE_END
G1 E-.04 F1800
M204 S10000
G17
G3 Z3 I1.217 J0 P1  F42000
;===================== date: 20250206 =====================

; don't support timelapse gcode in spiral_mode and by object sequence for I3 structure printer
; SKIPPABLE_START
; SKIPTYPE: timelapse
M622.1 S1 ; for prev firmware, default turned on
M1002 judge_flag timelapse_record_flag
M622 J1
G92 E0
G1 Z3
G1 X0 Y90 F18000 ; move to safe pos
G1 X-13.0 F3000 ; move to safe pos
M400
M1004 S5 P1  ; external shutter
M400 P300
M971 S11 C11 O0
G92 E0
G1 X0 F18000
M623

; SKIPTYPE: head_wrap_detect
M622.1 S1
M1002 judge_flag g39_3rd_layer_detect_flag
M622 J1
    ; enable nozzle clog detect at 3rd layer
    


    M622.1 S1
    M1002 judge_flag g39_detection_flag
    M622 J1
      
        M622.1 S0
        M1002 judge_flag g39_mass_exceed_flag
        M622 J1
        
            G392 S0
            M400
            G90
            M83
            M204 S5000
            G0 Z3 F4000
            G39.3 S1
            G0 Z3 F4000
            G392 S0
          
        M623
    
    M623
M623
; SKIPPABLE_END




G1 X80.95 Y85.326 F42000
G1 Z2.6
G1 E.8 F1800
; FEATURE: Sparse infill
; LINE_WIDTH: 0.45
G1 F3673
M204 S6000
G1 X80.95 Y83.698 E.05401
G1 X83.698 Y80.95 E.12889
G1 X80.95 Y80.95 E.09114
G1 X99.05 Y99.05 E.84908
G1 X99.05 Y96.302 E.09114
M73 P41 R11
G1 X96.302 Y99.05 E.12889
G1 X91.374 Y99.05 E.16349
G1 X80.95 Y88.626 E.48898
G1 X80.95 Y91.374 E.09114
G1 X91.374 Y80.95 E.48898
G1 X88.626 Y80.95 E.09114
G1 X99.05 Y91.374 E.48898
G1 X99.05 Y88.626 E.09114
G1 X88.626 Y99.05 E.48898
G1 X83.698 Y99.05 E.16349
G1 X80.95 Y96.302 E.12889
G1 X80.95 Y99.05 E.09114
G1 X99.05 Y80.95 E.84908
G1 X96.302 Y80.95 E.09114
G1 X99.05 Y83.698 E.12889
G1 X99.05 Y85.326 E.05401
; CHANGE_LAYER
; Z_HEIGHT: 2.8
; LAYER_HEIGHT: 0.2
; WIPE_START
G1 F15476.087
G1 X99.05 Y83.698 E-.61876
G1 X98.787 Y83.435 E-.14124
; WIPE_END
G1 E-.04 F1800
; layer num/total_layer_count: 14/100
; update layer progress
M73 L14
M991 S0 P13 ;notify layer change
; OBJECT_ID: 15
M204 S10000
G17
G3 Z3 I-1.216 J.047 P1  F42000
G1 X99.398 Y99.398 Z3
G1 Z2.8
G1 E.8 F1800
; FEATURE: Inner wall
G1 F3683
M204 S6000
G1 X80.602 Y99.398 E.62349
G1 X80.602 Y80.602 E.62349
G1 X99.398 Y80.602 E.62349
G1 X99.398 Y99.338 E.6215
M204 S250
G1 X99.79 Y99.79 F42000
; FEATURE: Outer wall
; LINE_WIDTH: 0.42
G1 F3683
M204 S5000
G1 X80.21 Y99.79 E.60164
G1 X80.21 Y80.21 E.60164
G1 X99.79 Y80.21 E.60164
G1 X99.79 Y99.73 E.5998
; WIPE_START
G1 F12000
M204 S6000
G1 X97.79 Y99.736 E-.76
; WIPE_END
G1 E-.04 F1800
M204 S10000
G17
G3 Z3.2 I1.217 J0 P1  F42000
;===================== date: 20250206 =====================

; don't support timelapse gcode in spiral_mode and by object sequence for I3 structure printer
; SKIPPABLE_START
; SKIPTYPE: timelapse
M622.1 S1 ; for prev firmware, default turned on
M1002 judge_flag timelapse_record_flag
M622 J1
G92 E0
G1 Z3.2
G1 X0 Y90 F18000 ; move to safe pos
G1 X-13.0 F3000 ; move to safe pos
M400
M1004 S5 P1  ; external shutter
M400 P300
M971 S11 C11 O0
G92 E0
G1 X0 F18000
M623

; SKIPTYPE: head_wrap_detect
M622.1 S1
M1002 judge_flag g39_3rd_layer_detect_flag
M622 J1
    ; enable nozzle clog detect at 3rd layer
    


    M622.1 S1
    M1002 judge_flag g39_detection_flag
    M622 J1
      
        M622.1 S0
        M1002 judge_flag g39_mass_exceed_flag
        M622 J1
        
            G392 S0
            M400
            G90
            M83
            M204 S5000
            G0 Z3.2 F4000
            G39.3 S1
            G0 Z3.2 F4000
            G392 S0
          
        M623
    
    M623
M623
; SKIPPABLE_END




G1 X99.05 Y85.326 F42000
G1 Z2.8
G1 E.8 F1800
; FEATURE: Sparse infill
; LINE_WIDTH: 0.45
G1 F3683
M204 S6000
G1 X99.05 Y83.698 E.05401
G1 X96.302 Y80.95 E.12889
G1 X99.05 Y80.95 E.09114
M73 P41 R10
G1 X80.95 Y99.05 E.84908
G1 X80.95 Y96.302 E.09114
G1 X83.698 Y99.05 E.12889
G1 X88.626 Y99.05 E.16349
G1 X99.05 Y88.626 E.48898
G1 X99.05 Y91.374 E.09114
G1 X88.626 Y80.95 E.48898
G1 X91.374 Y80.95 E.09114
G1 X80.95 Y91.374 E.48898
G1 X80.95 Y88.626 E.09114
G1 X91.374 Y99.05 E.48898
G1 X96.302 Y99.05 E.16349
G1 X99.05 Y96.302 E.12889
G1 X99.05 Y99.05 E.09114
G1 X80.95 Y80.95 E.84908
G1 X83.698 Y80.95 E.09114
G1 X80.95 Y83.698 E.12889
G1 X80.95 Y85.326 E.05401
; CHANGE_LAYER
; Z_HEIGHT: 3
; LAYER_HEIGHT: 0.2
; WIPE_START
G1 F15476.087
G1 X80.95 Y83.698 E-.61876
G1 X81.213 Y83.435 E-.14124
; WIPE_END
G1 E-.04 F1800
; layer num/total_layer_count: 15/100
; update layer progress
M73 L15
M991 S0 P14 ;notify layer change
; OBJECT_ID: 15
M204 S10000
G17
G3 Z3.2 I-.803 J.915 P1  F42000
G1 X99.398 Y99.398 Z3.2
G1 Z3
G1 E.8 F1800
; FEATURE: Inner wall
G1 F3673
M204 S6000
G1 X80.602 Y99.398 E.62349
G1 X80.602 Y80.602 E.62349
G1 X99.398 Y80.602 E.62349
G1 X99.398 Y99.338 E.6215
M204 S250
G1 X99.79 Y99.79 F42000
; FEATURE: Outer wall
; LINE_WIDTH: 0.42
G1 F3673
M204 S5000
G1 X80.21 Y99.79 E.60164
G1 X80.21 Y80.21 E.60164
G1 X99.79 Y80.21 E.60164
G1 X99.79 Y99.73 E.5998
; WIPE_START
M73 P42 R10
G1 F12000
M204 S6000
G1 X97.79 Y99.736 E-.76
; WIPE_END
G1 E-.04 F1800
M204 S10000
G17
G3 Z3.4 I1.217 J0 P1  F42000
;===================== date: 20250206 =====================

; don't support timelapse gcode in spiral_mode and by object sequence for I3 structure printer
; SKIPPABLE_START
; SKIPTYPE: timelapse
M622.1 S1 ; for prev firmware, default turned on
M1002 judge_flag timelapse_record_flag
M622 J1
G92 E0
G1 Z3.4
G1 X0 Y90 F18000 ; move to safe pos
G1 X-13.0 F3000 ; move to safe pos
M400
M1004 S5 P1  ; external shutter
M400 P300
M971 S11 C11 O0
G92 E0
G1 X0 F18000
M623

; SKIPTYPE: head_wrap_detect
M622.1 S1
M1002 judge_flag g39_3rd_layer_detect_flag
M622 J1
    ; enable nozzle clog detect at 3rd layer
    


    M622.1 S1
    M1002 judge_flag g39_detection_flag
    M622 J1
      
        M622.1 S0
        M1002 judge_flag g39_mass_exceed_flag
        M622 J1
        
            G392 S0
            M400
            G90
            M83
            M204 S5000
            G0 Z3.4 F4000
            G39.3 S1
            G0 Z3.4 F4000
            G392 S0
          
        M623
    
    M623
M623
; SKIPPABLE_END




G1 X80.95 Y85.326 F42000
G1 Z3
G1 E.8 F1800
; FEATURE: Sparse infill
; LINE_WIDTH: 0.45
G1 F3673
M204 S6000
G1 X80.95 Y83.698 E.05401
G1 X83.698 Y80.95 E.12889
G1 X80.95 Y80.95 E.09114
G1 X99.05 Y99.05 E.84908
G1 X99.05 Y96.302 E.09114
G1 X96.302 Y99.05 E.12889
G1 X91.374 Y99.05 E.16349
G1 X80.95 Y88.626 E.48898
G1 X80.95 Y91.374 E.09114
G1 X91.374 Y80.95 E.48898
G1 X88.626 Y80.95 E.09114
G1 X99.05 Y91.374 E.48898
G1 X99.05 Y88.626 E.09114
G1 X88.626 Y99.05 E.48898
G1 X83.698 Y99.05 E.16349
G1 X80.95 Y96.302 E.12889
G1 X80.95 Y99.05 E.09114
G1 X99.05 Y80.95 E.84908
G1 X96.302 Y80.95 E.09114
G1 X99.05 Y83.698 E.12889
G1 X99.05 Y85.326 E.05401
; CHANGE_LAYER
; Z_HEIGHT: 3.2
; LAYER_HEIGHT: 0.2
; WIPE_START
G1 F15476.087
G1 X99.05 Y83.698 E-.61876
G1 X98.787 Y83.435 E-.14124
; WIPE_END
G1 E-.04 F1800
; layer num/total_layer_count: 16/100
; update layer progress
M73 L16
M991 S0 P15 ;notify layer change
; OBJECT_ID: 15
M204 S10000
G17
G3 Z3.4 I-1.216 J.047 P1  F42000
G1 X99.398 Y99.398 Z3.4
G1 Z3.2
G1 E.8 F1800
; FEATURE: Inner wall
G1 F3683
M204 S6000
G1 X80.602 Y99.398 E.62349
G1 X80.602 Y80.602 E.62349
G1 X99.398 Y80.602 E.62349
G1 X99.398 Y99.338 E.6215
M204 S250
G1 X99.79 Y99.79 F42000
; FEATURE: Outer wall
; LINE_WIDTH: 0.42
G1 F3683
M204 S5000
G1 X80.21 Y99.79 E.60164
G1 X80.21 Y80.21 E.60164
G1 X99.79 Y80.21 E.60164
G1 X99.79 Y99.73 E.5998
; WIPE_START
G1 F12000
M204 S6000
G1 X97.79 Y99.736 E-.76
; WIPE_END
G1 E-.04 F1800
M204 S10000
G17
G3 Z3.6 I1.217 J0 P1  F42000
;===================== date: 20250206 =====================

; don't support timelapse gcode in spiral_mode and by object sequence for I3 structure printer
; SKIPPABLE_START
; SKIPTYPE: timelapse
M622.1 S1 ; for prev firmware, default turned on
M1002 judge_flag timelapse_record_flag
M622 J1
G92 E0
G1 Z3.6
G1 X0 Y90 F18000 ; move to safe pos
G1 X-13.0 F3000 ; move to safe pos
M400
M1004 S5 P1  ; external shutter
M400 P300
M971 S11 C11 O0
G92 E0
G1 X0 F18000
M623

; SKIPTYPE: head_wrap_detect
M622.1 S1
M1002 judge_flag g39_3rd_layer_detect_flag
M622 J1
    ; enable nozzle clog detect at 3rd layer
    


    M622.1 S1
    M1002 judge_flag g39_detection_flag
    M622 J1
      
        M622.1 S0
        M1002 judge_flag g39_mass_exceed_flag
        M622 J1
        
            G392 S0
            M400
            G90
            M83
            M204 S5000
            G0 Z3.6 F4000
            G39.3 S1
            G0 Z3.6 F4000
            G392 S0
          
        M623
    
    M623
M623
; SKIPPABLE_END




G1 X99.05 Y85.326 F42000
G1 Z3.2
G1 E.8 F1800
; FEATURE: Sparse infill
; LINE_WIDTH: 0.45
G1 F3683
M204 S6000
G1 X99.05 Y83.698 E.05401
G1 X96.302 Y80.95 E.12889
G1 X99.05 Y80.95 E.09114
G1 X80.95 Y99.05 E.84908
G1 X80.95 Y96.302 E.09114
G1 X83.698 Y99.05 E.12889
G1 X88.626 Y99.05 E.16349
G1 X99.05 Y88.626 E.48898
G1 X99.05 Y91.374 E.09114
G1 X88.626 Y80.95 E.48898
G1 X91.374 Y80.95 E.09114
G1 X80.95 Y91.374 E.48898
G1 X80.95 Y88.626 E.09114
G1 X91.374 Y99.05 E.48898
G1 X96.302 Y99.05 E.16349
G1 X99.05 Y96.302 E.12889
G1 X99.05 Y99.05 E.09114
G1 X80.95 Y80.95 E.84908
G1 X83.698 Y80.95 E.09114
G1 X80.95 Y83.698 E.12889
G1 X80.95 Y85.326 E.05401
; CHANGE_LAYER
; Z_HEIGHT: 3.4
; LAYER_HEIGHT: 0.2
; WIPE_START
G1 F15476.087
G1 X80.95 Y83.698 E-.61876
M73 P43 R10
G1 X81.213 Y83.435 E-.14124
; WIPE_END
G1 E-.04 F1800
; layer num/total_layer_count: 17/100
; update layer progress
M73 L17
M991 S0 P16 ;notify layer change
; OBJECT_ID: 15
M204 S10000
G17
G3 Z3.6 I-.803 J.915 P1  F42000
G1 X99.398 Y99.398 Z3.6
G1 Z3.4
G1 E.8 F1800
; FEATURE: Inner wall
G1 F3673
M204 S6000
G1 X80.602 Y99.398 E.62349
G1 X80.602 Y80.602 E.62349
G1 X99.398 Y80.602 E.62349
G1 X99.398 Y99.338 E.6215
M204 S250
G1 X99.79 Y99.79 F42000
; FEATURE: Outer wall
; LINE_WIDTH: 0.42
G1 F3673
M204 S5000
G1 X80.21 Y99.79 E.60164
G1 X80.21 Y80.21 E.60164
G1 X99.79 Y80.21 E.60164
G1 X99.79 Y99.73 E.5998
; WIPE_START
G1 F12000
M204 S6000
G1 X97.79 Y99.736 E-.76
; WIPE_END
G1 E-.04 F1800
M204 S10000
G17
G3 Z3.8 I1.217 J0 P1  F42000
;===================== date: 20250206 =====================

; don't support timelapse gcode in spiral_mode and by object sequence for I3 structure printer
; SKIPPABLE_START
; SKIPTYPE: timelapse
M622.1 S1 ; for prev firmware, default turned on
M1002 judge_flag timelapse_record_flag
M622 J1
G92 E0
G1 Z3.8
G1 X0 Y90 F18000 ; move to safe pos
G1 X-13.0 F3000 ; move to safe pos
M400
M1004 S5 P1  ; external shutter
M400 P300
M971 S11 C11 O0
G92 E0
G1 X0 F18000
M623

; SKIPTYPE: head_wrap_detect
M622.1 S1
M1002 judge_flag g39_3rd_layer_detect_flag
M622 J1
    ; enable nozzle clog detect at 3rd layer
    


    M622.1 S1
    M1002 judge_flag g39_detection_flag
    M622 J1
      
        M622.1 S0
        M1002 judge_flag g39_mass_exceed_flag
        M622 J1
        
            G392 S0
            M400
            G90
            M83
            M204 S5000
            G0 Z3.8 F4000
            G39.3 S1
            G0 Z3.8 F4000
            G392 S0
          
        M623
    
    M623
M623
; SKIPPABLE_END




G1 X80.95 Y85.326 F42000
G1 Z3.4
G1 E.8 F1800
; FEATURE: Sparse infill
; LINE_WIDTH: 0.45
G1 F3673
M204 S6000
G1 X80.95 Y83.698 E.05401
G1 X83.698 Y80.95 E.12889
G1 X80.95 Y80.95 E.09114
G1 X99.05 Y99.05 E.84908
G1 X99.05 Y96.302 E.09114
G1 X96.302 Y99.05 E.12889
G1 X91.374 Y99.05 E.16349
G1 X80.95 Y88.626 E.48898
G1 X80.95 Y91.374 E.09114
G1 X91.374 Y80.95 E.48898
G1 X88.626 Y80.95 E.09114
G1 X99.05 Y91.374 E.48898
G1 X99.05 Y88.626 E.09114
G1 X88.626 Y99.05 E.48898
G1 X83.698 Y99.05 E.16349
G1 X80.95 Y96.302 E.12889
G1 X80.95 Y99.05 E.09114
G1 X99.05 Y80.95 E.84908
G1 X96.302 Y80.95 E.09114
G1 X99.05 Y83.698 E.12889
G1 X99.05 Y85.326 E.05401
; CHANGE_LAYER
; Z_HEIGHT: 3.6
; LAYER_HEIGHT: 0.2
; WIPE_START
G1 F15476.087
G1 X99.05 Y83.698 E-.61876
G1 X98.787 Y83.435 E-.14124
; WIPE_END
G1 E-.04 F1800
; layer num/total_layer_count: 18/100
; update layer progress
M73 L18
M991 S0 P17 ;notify layer change
; OBJECT_ID: 15
M204 S10000
G17
G3 Z3.8 I-1.216 J.047 P1  F42000
G1 X99.398 Y99.398 Z3.8
G1 Z3.6
G1 E.8 F1800
; FEATURE: Inner wall
G1 F3683
M204 S6000
G1 X80.602 Y99.398 E.62349
G1 X80.602 Y80.602 E.62349
G1 X99.398 Y80.602 E.62349
G1 X99.398 Y99.338 E.6215
M204 S250
G1 X99.79 Y99.79 F42000
; FEATURE: Outer wall
; LINE_WIDTH: 0.42
G1 F3683
M204 S5000
G1 X80.21 Y99.79 E.60164
G1 X80.21 Y80.21 E.60164
G1 X99.79 Y80.21 E.60164
G1 X99.79 Y99.73 E.5998
; WIPE_START
G1 F12000
M204 S6000
G1 X97.79 Y99.736 E-.76
; WIPE_END
G1 E-.04 F1800
M204 S10000
G17
G3 Z4 I1.217 J0 P1  F42000
;===================== date: 20250206 =====================

; don't support timelapse gcode in spiral_mode and by object sequence for I3 structure printer
; SKIPPABLE_START
; SKIPTYPE: timelapse
M622.1 S1 ; for prev firmware, default turned on
M1002 judge_flag timelapse_record_flag
M622 J1
G92 E0
G1 Z4
G1 X0 Y90 F18000 ; move to safe pos
G1 X-13.0 F3000 ; move to safe pos
M400
M1004 S5 P1  ; external shutter
M400 P300
M971 S11 C11 O0
G92 E0
G1 X0 F18000
M623

; SKIPTYPE: head_wrap_detect
M622.1 S1
M1002 judge_flag g39_3rd_layer_detect_flag
M622 J1
    ; enable nozzle clog detect at 3rd layer
    


    M622.1 S1
    M1002 judge_flag g39_detection_flag
    M622 J1
      
        M622.1 S0
        M1002 judge_flag g39_mass_exceed_flag
        M622 J1
        
            G392 S0
            M400
            G90
            M83
            M204 S5000
            G0 Z4 F4000
            G39.3 S1
            G0 Z4 F4000
            G392 S0
          
        M623
    
    M623
M623
; SKIPPABLE_END




G1 X99.05 Y85.326 F42000
G1 Z3.6
G1 E.8 F1800
; FEATURE: Sparse infill
; LINE_WIDTH: 0.45
G1 F3683
M204 S6000
G1 X99.05 Y83.698 E.05401
G1 X96.302 Y80.95 E.12889
G1 X99.05 Y80.95 E.09114
G1 X80.95 Y99.05 E.84908
M73 P44 R10
G1 X80.95 Y96.302 E.09114
G1 X83.698 Y99.05 E.12889
G1 X88.626 Y99.05 E.16349
G1 X99.05 Y88.626 E.48898
G1 X99.05 Y91.374 E.09114
G1 X88.626 Y80.95 E.48898
G1 X91.374 Y80.95 E.09114
G1 X80.95 Y91.374 E.48898
G1 X80.95 Y88.626 E.09114
G1 X91.374 Y99.05 E.48898
G1 X96.302 Y99.05 E.16349
G1 X99.05 Y96.302 E.12889
G1 X99.05 Y99.05 E.09114
G1 X80.95 Y80.95 E.84908
G1 X83.698 Y80.95 E.09114
G1 X80.95 Y83.698 E.12889
G1 X80.95 Y85.326 E.05401
; CHANGE_LAYER
; Z_HEIGHT: 3.8
; LAYER_HEIGHT: 0.2
; WIPE_START
G1 F15476.087
G1 X80.95 Y83.698 E-.61876
G1 X81.213 Y83.435 E-.14124
; WIPE_END
G1 E-.04 F1800
; layer num/total_layer_count: 19/100
; update layer progress
M73 L19
M991 S0 P18 ;notify layer change
; OBJECT_ID: 15
M204 S10000
G17
G3 Z4 I-.803 J.915 P1  F42000
G1 X99.398 Y99.398 Z4
G1 Z3.8
G1 E.8 F1800
; FEATURE: Inner wall
G1 F3673
M204 S6000
G1 X80.602 Y99.398 E.62349
G1 X80.602 Y80.602 E.62349
G1 X99.398 Y80.602 E.62349
G1 X99.398 Y99.338 E.6215
M204 S250
G1 X99.79 Y99.79 F42000
; FEATURE: Outer wall
; LINE_WIDTH: 0.42
G1 F3673
M204 S5000
G1 X80.21 Y99.79 E.60164
G1 X80.21 Y80.21 E.60164
G1 X99.79 Y80.21 E.60164
G1 X99.79 Y99.73 E.5998
; WIPE_START
G1 F12000
M204 S6000
G1 X97.79 Y99.736 E-.76
; WIPE_END
G1 E-.04 F1800
M204 S10000
G17
G3 Z4.2 I1.217 J0 P1  F42000
;===================== date: 20250206 =====================

; don't support timelapse gcode in spiral_mode and by object sequence for I3 structure printer
; SKIPPABLE_START
; SKIPTYPE: timelapse
M622.1 S1 ; for prev firmware, default turned on
M1002 judge_flag timelapse_record_flag
M622 J1
G92 E0
G1 Z4.2
G1 X0 Y90 F18000 ; move to safe pos
G1 X-13.0 F3000 ; move to safe pos
M400
M1004 S5 P1  ; external shutter
M400 P300
M971 S11 C11 O0
G92 E0
G1 X0 F18000
M623

; SKIPTYPE: head_wrap_detect
M622.1 S1
M1002 judge_flag g39_3rd_layer_detect_flag
M622 J1
    ; enable nozzle clog detect at 3rd layer
    


    M622.1 S1
    M1002 judge_flag g39_detection_flag
    M622 J1
      
        M622.1 S0
        M1002 judge_flag g39_mass_exceed_flag
        M622 J1
        
            G392 S0
            M400
            G90
            M83
            M204 S5000
            G0 Z4.2 F4000
            G39.3 S1
            G0 Z4.2 F4000
            G392 S0
          
        M623
    
    M623
M623
; SKIPPABLE_END




G1 X80.95 Y85.326 F42000
G1 Z3.8
G1 E.8 F1800
; FEATURE: Sparse infill
; LINE_WIDTH: 0.45
G1 F3673
M204 S6000
G1 X80.95 Y83.698 E.05401
G1 X83.698 Y80.95 E.12889
G1 X80.95 Y80.95 E.09114
G1 X99.05 Y99.05 E.84908
G1 X99.05 Y96.302 E.09114
G1 X96.302 Y99.05 E.12889
G1 X91.374 Y99.05 E.16349
G1 X80.95 Y88.626 E.48898
G1 X80.95 Y91.374 E.09114
G1 X91.374 Y80.95 E.48898
G1 X88.626 Y80.95 E.09114
G1 X99.05 Y91.374 E.48898
G1 X99.05 Y88.626 E.09114
G1 X88.626 Y99.05 E.48898
G1 X83.698 Y99.05 E.16349
G1 X80.95 Y96.302 E.12889
G1 X80.95 Y99.05 E.09114
G1 X99.05 Y80.95 E.84908
G1 X96.302 Y80.95 E.09114
G1 X99.05 Y83.698 E.12889
G1 X99.05 Y85.326 E.05401
; CHANGE_LAYER
; Z_HEIGHT: 4
; LAYER_HEIGHT: 0.2
; WIPE_START
G1 F15476.087
G1 X99.05 Y83.698 E-.61876
G1 X98.787 Y83.435 E-.14124
; WIPE_END
G1 E-.04 F1800
; layer num/total_layer_count: 20/100
; update layer progress
M73 L20
M991 S0 P19 ;notify layer change
; OBJECT_ID: 15
M204 S10000
G17
G3 Z4.2 I-1.216 J.047 P1  F42000
G1 X99.398 Y99.398 Z4.2
G1 Z4
G1 E.8 F1800
; FEATURE: Inner wall
G1 F3683
M204 S6000
G1 X80.602 Y99.398 E.62349
G1 X80.602 Y80.602 E.62349
G1 X99.398 Y80.602 E.62349
G1 X99.398 Y99.338 E.6215
M204 S250
G1 X99.79 Y99.79 F42000
; FEATURE: Outer wall
; LINE_WIDTH: 0.42
G1 F3683
M204 S5000
G1 X80.21 Y99.79 E.60164
G1 X80.21 Y80.21 E.60164
G1 X99.79 Y80.21 E.60164
G1 X99.79 Y99.73 E.5998
; WIPE_START
G1 F12000
M204 S6000
G1 X97.79 Y99.736 E-.76
; WIPE_END
G1 E-.04 F1800
M204 S10000
G17
G3 Z4.4 I1.217 J0 P1  F42000
;===================== date: 20250206 =====================

; don't support timelapse gcode in spiral_mode and by object sequence for I3 structure printer
; SKIPPABLE_START
; SKIPTYPE: timelapse
M622.1 S1 ; for prev firmware, default turned on
M1002 judge_flag timelapse_record_flag
M622 J1
G92 E0
G1 Z4.4
M73 P45 R10
G1 X0 Y90 F18000 ; move to safe pos
G1 X-13.0 F3000 ; move to safe pos
M400
M1004 S5 P1  ; external shutter
M400 P300
M971 S11 C11 O0
G92 E0
G1 X0 F18000
M623

; SKIPTYPE: head_wrap_detect
M622.1 S1
M1002 judge_flag g39_3rd_layer_detect_flag
M622 J1
    ; enable nozzle clog detect at 3rd layer
    


    M622.1 S1
    M1002 judge_flag g39_detection_flag
    M622 J1
      
        M622.1 S0
        M1002 judge_flag g39_mass_exceed_flag
        M622 J1
        
            G392 S0
            M400
            G90
            M83
            M204 S5000
            G0 Z4.4 F4000
            G39.3 S1
            G0 Z4.4 F4000
            G392 S0
          
        M623
    
    M623
M623
; SKIPPABLE_END




G1 X99.05 Y85.326 F42000
G1 Z4
G1 E.8 F1800
; FEATURE: Sparse infill
; LINE_WIDTH: 0.45
G1 F3683
M204 S6000
G1 X99.05 Y83.698 E.05401
G1 X96.302 Y80.95 E.12889
G1 X99.05 Y80.95 E.09114
G1 X80.95 Y99.05 E.84908
G1 X80.95 Y96.302 E.09114
G1 X83.698 Y99.05 E.12889
G1 X88.626 Y99.05 E.16349
G1 X99.05 Y88.626 E.48898
G1 X99.05 Y91.374 E.09114
G1 X88.626 Y80.95 E.48898
G1 X91.374 Y80.95 E.09114
G1 X80.95 Y91.374 E.48898
G1 X80.95 Y88.626 E.09114
G1 X91.374 Y99.05 E.48898
G1 X96.302 Y99.05 E.16349
G1 X99.05 Y96.302 E.12889
G1 X99.05 Y99.05 E.09114
G1 X80.95 Y80.95 E.84908
G1 X83.698 Y80.95 E.09114
G1 X80.95 Y83.698 E.12889
G1 X80.95 Y85.326 E.05401
; CHANGE_LAYER
; Z_HEIGHT: 4.2
; LAYER_HEIGHT: 0.2
; WIPE_START
G1 F15476.087
G1 X80.95 Y83.698 E-.61876
G1 X81.213 Y83.435 E-.14124
; WIPE_END
G1 E-.04 F1800
; layer num/total_layer_count: 21/100
; update layer progress
M73 L21
M991 S0 P20 ;notify layer change
; OBJECT_ID: 15
M204 S10000
G17
G3 Z4.4 I-.803 J.915 P1  F42000
G1 X99.398 Y99.398 Z4.4
G1 Z4.2
G1 E.8 F1800
; FEATURE: Inner wall
G1 F3673
M204 S6000
G1 X80.602 Y99.398 E.62349
G1 X80.602 Y80.602 E.62349
G1 X99.398 Y80.602 E.62349
G1 X99.398 Y99.338 E.6215
M204 S250
G1 X99.79 Y99.79 F42000
; FEATURE: Outer wall
; LINE_WIDTH: 0.42
G1 F3673
M204 S5000
G1 X80.21 Y99.79 E.60164
G1 X80.21 Y80.21 E.60164
G1 X99.79 Y80.21 E.60164
G1 X99.79 Y99.73 E.5998
; WIPE_START
G1 F12000
M204 S6000
G1 X97.79 Y99.736 E-.76
; WIPE_END
G1 E-.04 F1800
M204 S10000
G17
G3 Z4.6 I1.217 J0 P1  F42000
;===================== date: 20250206 =====================

; don't support timelapse gcode in spiral_mode and by object sequence for I3 structure printer
; SKIPPABLE_START
; SKIPTYPE: timelapse
M622.1 S1 ; for prev firmware, default turned on
M1002 judge_flag timelapse_record_flag
M622 J1
G92 E0
G1 Z4.6
G1 X0 Y90 F18000 ; move to safe pos
G1 X-13.0 F3000 ; move to safe pos
M400
M1004 S5 P1  ; external shutter
M400 P300
M971 S11 C11 O0
G92 E0
G1 X0 F18000
M623

; SKIPTYPE: head_wrap_detect
M622.1 S1
M1002 judge_flag g39_3rd_layer_detect_flag
M622 J1
    ; enable nozzle clog detect at 3rd layer
    


    M622.1 S1
    M1002 judge_flag g39_detection_flag
    M622 J1
      
        M622.1 S0
        M1002 judge_flag g39_mass_exceed_flag
        M622 J1
        
            G392 S0
            M400
            G90
            M83
            M204 S5000
            G0 Z4.6 F4000
            G39.3 S1
            G0 Z4.6 F4000
            G392 S0
          
        M623
    
    M623
M623
; SKIPPABLE_END




G1 X80.95 Y85.326 F42000
G1 Z4.2
G1 E.8 F1800
; FEATURE: Sparse infill
; LINE_WIDTH: 0.45
G1 F3673
M204 S6000
G1 X80.95 Y83.698 E.05401
G1 X83.698 Y80.95 E.12889
G1 X80.95 Y80.95 E.09114
G1 X99.05 Y99.05 E.84908
G1 X99.05 Y96.302 E.09114
G1 X96.302 Y99.05 E.12889
G1 X91.374 Y99.05 E.16349
G1 X80.95 Y88.626 E.48898
G1 X80.95 Y91.374 E.09114
G1 X91.374 Y80.95 E.48898
G1 X88.626 Y80.95 E.09114
G1 X99.05 Y91.374 E.48898
G1 X99.05 Y88.626 E.09114
G1 X88.626 Y99.05 E.48898
G1 X83.698 Y99.05 E.16349
G1 X80.95 Y96.302 E.12889
G1 X80.95 Y99.05 E.09114
G1 X99.05 Y80.95 E.84908
G1 X96.302 Y80.95 E.09114
G1 X99.05 Y83.698 E.12889
G1 X99.05 Y85.326 E.05401
; CHANGE_LAYER
; Z_HEIGHT: 4.4
; LAYER_HEIGHT: 0.2
; WIPE_START
G1 F15476.087
G1 X99.05 Y83.698 E-.61876
G1 X98.787 Y83.435 E-.14124
; WIPE_END
M73 P46 R10
G1 E-.04 F1800
; layer num/total_layer_count: 22/100
; update layer progress
M73 L22
M991 S0 P21 ;notify layer change
; OBJECT_ID: 15
M204 S10000
G17
G3 Z4.6 I-1.216 J.047 P1  F42000
G1 X99.398 Y99.398 Z4.6
G1 Z4.4
G1 E.8 F1800
; FEATURE: Inner wall
G1 F3683
M204 S6000
G1 X80.602 Y99.398 E.62349
G1 X80.602 Y80.602 E.62349
G1 X99.398 Y80.602 E.62349
G1 X99.398 Y99.338 E.6215
M204 S250
G1 X99.79 Y99.79 F42000
; FEATURE: Outer wall
; LINE_WIDTH: 0.42
G1 F3683
M204 S5000
G1 X80.21 Y99.79 E.60164
G1 X80.21 Y80.21 E.60164
G1 X99.79 Y80.21 E.60164
G1 X99.79 Y99.73 E.5998
; WIPE_START
G1 F12000
M204 S6000
G1 X97.79 Y99.736 E-.76
; WIPE_END
G1 E-.04 F1800
M204 S10000
G17
G3 Z4.8 I1.217 J0 P1  F42000
;===================== date: 20250206 =====================

; don't support timelapse gcode in spiral_mode and by object sequence for I3 structure printer
; SKIPPABLE_START
; SKIPTYPE: timelapse
M622.1 S1 ; for prev firmware, default turned on
M1002 judge_flag timelapse_record_flag
M622 J1
G92 E0
G1 Z4.8
G1 X0 Y90 F18000 ; move to safe pos
G1 X-13.0 F3000 ; move to safe pos
M400
M1004 S5 P1  ; external shutter
M400 P300
M971 S11 C11 O0
G92 E0
G1 X0 F18000
M623

; SKIPTYPE: head_wrap_detect
M622.1 S1
M1002 judge_flag g39_3rd_layer_detect_flag
M622 J1
    ; enable nozzle clog detect at 3rd layer
    


    M622.1 S1
    M1002 judge_flag g39_detection_flag
    M622 J1
      
        M622.1 S0
        M1002 judge_flag g39_mass_exceed_flag
        M622 J1
        
            G392 S0
            M400
            G90
            M83
            M204 S5000
            G0 Z4.8 F4000
            G39.3 S1
            G0 Z4.8 F4000
            G392 S0
          
        M623
    
    M623
M623
; SKIPPABLE_END




G1 X99.05 Y85.326 F42000
G1 Z4.4
G1 E.8 F1800
; FEATURE: Sparse infill
; LINE_WIDTH: 0.45
G1 F3683
M204 S6000
G1 X99.05 Y83.698 E.05401
G1 X96.302 Y80.95 E.12889
G1 X99.05 Y80.95 E.09114
G1 X80.95 Y99.05 E.84908
G1 X80.95 Y96.302 E.09114
G1 X83.698 Y99.05 E.12889
G1 X88.626 Y99.05 E.16349
G1 X99.05 Y88.626 E.48898
G1 X99.05 Y91.374 E.09114
G1 X88.626 Y80.95 E.48898
G1 X91.374 Y80.95 E.09114
G1 X80.95 Y91.374 E.48898
G1 X80.95 Y88.626 E.09114
G1 X91.374 Y99.05 E.48898
G1 X96.302 Y99.05 E.16349
G1 X99.05 Y96.302 E.12889
G1 X99.05 Y99.05 E.09114
G1 X80.95 Y80.95 E.84908
G1 X83.698 Y80.95 E.09114
G1 X80.95 Y83.698 E.12889
G1 X80.95 Y85.326 E.05401
; CHANGE_LAYER
; Z_HEIGHT: 4.6
; LAYER_HEIGHT: 0.2
; WIPE_START
G1 F15476.087
G1 X80.95 Y83.698 E-.61876
G1 X81.213 Y83.435 E-.14124
; WIPE_END
G1 E-.04 F1800
; layer num/total_layer_count: 23/100
; update layer progress
M73 L23
M991 S0 P22 ;notify layer change
; OBJECT_ID: 15
M204 S10000
G17
G3 Z4.8 I-.803 J.915 P1  F42000
G1 X99.398 Y99.398 Z4.8
G1 Z4.6
G1 E.8 F1800
; FEATURE: Inner wall
G1 F3673
M204 S6000
G1 X80.602 Y99.398 E.62349
G1 X80.602 Y80.602 E.62349
G1 X99.398 Y80.602 E.62349
G1 X99.398 Y99.338 E.6215
M204 S250
G1 X99.79 Y99.79 F42000
; FEATURE: Outer wall
; LINE_WIDTH: 0.42
G1 F3673
M204 S5000
G1 X80.21 Y99.79 E.60164
G1 X80.21 Y80.21 E.60164
G1 X99.79 Y80.21 E.60164
G1 X99.79 Y99.73 E.5998
; WIPE_START
G1 F12000
M204 S6000
G1 X97.79 Y99.736 E-.76
; WIPE_END
G1 E-.04 F1800
M204 S10000
G17
G3 Z5 I1.217 J0 P1  F42000
;===================== date: 20250206 =====================

; don't support timelapse gcode in spiral_mode and by object sequence for I3 structure printer
; SKIPPABLE_START
; SKIPTYPE: timelapse
M622.1 S1 ; for prev firmware, default turned on
M1002 judge_flag timelapse_record_flag
M622 J1
G92 E0
G1 Z5
G1 X0 Y90 F18000 ; move to safe pos
G1 X-13.0 F3000 ; move to safe pos
M400
M1004 S5 P1  ; external shutter
M400 P300
M971 S11 C11 O0
G92 E0
G1 X0 F18000
M623

; SKIPTYPE: head_wrap_detect
M622.1 S1
M1002 judge_flag g39_3rd_layer_detect_flag
M622 J1
    ; enable nozzle clog detect at 3rd layer
    


    M622.1 S1
    M1002 judge_flag g39_detection_flag
    M622 J1
      
        M622.1 S0
        M1002 judge_flag g39_mass_exceed_flag
        M622 J1
        
            G392 S0
            M400
            G90
            M83
            M204 S5000
            G0 Z5 F4000
            G39.3 S1
            G0 Z5 F4000
            G392 S0
          
        M623
    
    M623
M623
; SKIPPABLE_END




G1 X80.95 Y85.326 F42000
G1 Z4.6
G1 E.8 F1800
; FEATURE: Sparse infill
; LINE_WIDTH: 0.45
M73 P46 R9
G1 F3673
M204 S6000
G1 X80.95 Y83.698 E.05401
G1 X83.698 Y80.95 E.12889
G1 X80.95 Y80.95 E.09114
G1 X99.05 Y99.05 E.84908
G1 X99.05 Y96.302 E.09114
M73 P47 R9
G1 X96.302 Y99.05 E.12889
G1 X91.374 Y99.05 E.16349
G1 X80.95 Y88.626 E.48898
G1 X80.95 Y91.374 E.09114
G1 X91.374 Y80.95 E.48898
G1 X88.626 Y80.95 E.09114
G1 X99.05 Y91.374 E.48898
G1 X99.05 Y88.626 E.09114
G1 X88.626 Y99.05 E.48898
G1 X83.698 Y99.05 E.16349
G1 X80.95 Y96.302 E.12889
G1 X80.95 Y99.05 E.09114
G1 X99.05 Y80.95 E.84908
G1 X96.302 Y80.95 E.09114
G1 X99.05 Y83.698 E.12889
G1 X99.05 Y85.326 E.05401
; CHANGE_LAYER
; Z_HEIGHT: 4.8
; LAYER_HEIGHT: 0.2
; WIPE_START
G1 F15476.087
G1 X99.05 Y83.698 E-.61876
G1 X98.787 Y83.435 E-.14124
; WIPE_END
G1 E-.04 F1800
; layer num/total_layer_count: 24/100
; update layer progress
M73 L24
M991 S0 P23 ;notify layer change
; OBJECT_ID: 15
M204 S10000
G17
G3 Z5 I-1.216 J.047 P1  F42000
G1 X99.398 Y99.398 Z5
G1 Z4.8
G1 E.8 F1800
; FEATURE: Inner wall
G1 F3683
M204 S6000
G1 X80.602 Y99.398 E.62349
G1 X80.602 Y80.602 E.62349
G1 X99.398 Y80.602 E.62349
G1 X99.398 Y99.338 E.6215
M204 S250
G1 X99.79 Y99.79 F42000
; FEATURE: Outer wall
; LINE_WIDTH: 0.42
G1 F3683
M204 S5000
G1 X80.21 Y99.79 E.60164
G1 X80.21 Y80.21 E.60164
G1 X99.79 Y80.21 E.60164
G1 X99.79 Y99.73 E.5998
; WIPE_START
G1 F12000
M204 S6000
G1 X97.79 Y99.736 E-.76
; WIPE_END
G1 E-.04 F1800
M204 S10000
G17
G3 Z5.2 I1.217 J0 P1  F42000
;===================== date: 20250206 =====================

; don't support timelapse gcode in spiral_mode and by object sequence for I3 structure printer
; SKIPPABLE_START
; SKIPTYPE: timelapse
M622.1 S1 ; for prev firmware, default turned on
M1002 judge_flag timelapse_record_flag
M622 J1
G92 E0
G1 Z5.2
G1 X0 Y90 F18000 ; move to safe pos
G1 X-13.0 F3000 ; move to safe pos
M400
M1004 S5 P1  ; external shutter
M400 P300
M971 S11 C11 O0
G92 E0
G1 X0 F18000
M623

; SKIPTYPE: head_wrap_detect
M622.1 S1
M1002 judge_flag g39_3rd_layer_detect_flag
M622 J1
    ; enable nozzle clog detect at 3rd layer
    


    M622.1 S1
    M1002 judge_flag g39_detection_flag
    M622 J1
      
        M622.1 S0
        M1002 judge_flag g39_mass_exceed_flag
        M622 J1
        
            G392 S0
            M400
            G90
            M83
            M204 S5000
            G0 Z5.2 F4000
            G39.3 S1
            G0 Z5.2 F4000
            G392 S0
          
        M623
    
    M623
M623
; SKIPPABLE_END




G1 X99.05 Y85.326 F42000
G1 Z4.8
G1 E.8 F1800
; FEATURE: Sparse infill
; LINE_WIDTH: 0.45
G1 F3683
M204 S6000
G1 X99.05 Y83.698 E.05401
G1 X96.302 Y80.95 E.12889
G1 X99.05 Y80.95 E.09114
G1 X80.95 Y99.05 E.84908
G1 X80.95 Y96.302 E.09114
G1 X83.698 Y99.05 E.12889
G1 X88.626 Y99.05 E.16349
G1 X99.05 Y88.626 E.48898
G1 X99.05 Y91.374 E.09114
G1 X88.626 Y80.95 E.48898
G1 X91.374 Y80.95 E.09114
G1 X80.95 Y91.374 E.48898
G1 X80.95 Y88.626 E.09114
G1 X91.374 Y99.05 E.48898
G1 X96.302 Y99.05 E.16349
G1 X99.05 Y96.302 E.12889
G1 X99.05 Y99.05 E.09114
G1 X80.95 Y80.95 E.84908
G1 X83.698 Y80.95 E.09114
G1 X80.95 Y83.698 E.12889
G1 X80.95 Y85.326 E.05401
; CHANGE_LAYER
; Z_HEIGHT: 5
; LAYER_HEIGHT: 0.2
; WIPE_START
G1 F15476.087
G1 X80.95 Y83.698 E-.61876
G1 X81.213 Y83.435 E-.14124
; WIPE_END
G1 E-.04 F1800
; layer num/total_layer_count: 25/100
; update layer progress
M73 L25
M991 S0 P24 ;notify layer change
; OBJECT_ID: 15
M204 S10000
G17
G3 Z5.2 I-.803 J.915 P1  F42000
G1 X99.398 Y99.398 Z5.2
G1 Z5
G1 E.8 F1800
; FEATURE: Inner wall
G1 F3673
M204 S6000
G1 X80.602 Y99.398 E.62349
G1 X80.602 Y80.602 E.62349
G1 X99.398 Y80.602 E.62349
G1 X99.398 Y99.338 E.6215
M204 S250
G1 X99.79 Y99.79 F42000
; FEATURE: Outer wall
; LINE_WIDTH: 0.42
G1 F3673
M204 S5000
G1 X80.21 Y99.79 E.60164
G1 X80.21 Y80.21 E.60164
G1 X99.79 Y80.21 E.60164
G1 X99.79 Y99.73 E.5998
; WIPE_START
M73 P48 R9
G1 F12000
M204 S6000
G1 X97.79 Y99.736 E-.76
; WIPE_END
G1 E-.04 F1800
M204 S10000
G17
G3 Z5.4 I1.217 J0 P1  F42000
;===================== date: 20250206 =====================

; don't support timelapse gcode in spiral_mode and by object sequence for I3 structure printer
; SKIPPABLE_START
; SKIPTYPE: timelapse
M622.1 S1 ; for prev firmware, default turned on
M1002 judge_flag timelapse_record_flag
M622 J1
G92 E0
G1 Z5.4
G1 X0 Y90 F18000 ; move to safe pos
G1 X-13.0 F3000 ; move to safe pos
M400
M1004 S5 P1  ; external shutter
M400 P300
M971 S11 C11 O0
G92 E0
G1 X0 F18000
M623

; SKIPTYPE: head_wrap_detect
M622.1 S1
M1002 judge_flag g39_3rd_layer_detect_flag
M622 J1
    ; enable nozzle clog detect at 3rd layer
    


    M622.1 S1
    M1002 judge_flag g39_detection_flag
    M622 J1
      
        M622.1 S0
        M1002 judge_flag g39_mass_exceed_flag
        M622 J1
        
            G392 S0
            M400
            G90
            M83
            M204 S5000
            G0 Z5.4 F4000
            G39.3 S1
            G0 Z5.4 F4000
            G392 S0
          
        M623
    
    M623
M623
; SKIPPABLE_END




G1 X80.95 Y85.326 F42000
G1 Z5
G1 E.8 F1800
; FEATURE: Sparse infill
; LINE_WIDTH: 0.45
G1 F3673
M204 S6000
G1 X80.95 Y83.698 E.05401
G1 X83.698 Y80.95 E.12889
G1 X80.95 Y80.95 E.09114
G1 X99.05 Y99.05 E.84908
G1 X99.05 Y96.302 E.09114
G1 X96.302 Y99.05 E.12889
G1 X91.374 Y99.05 E.16349
G1 X80.95 Y88.626 E.48898
G1 X80.95 Y91.374 E.09114
G1 X91.374 Y80.95 E.48898
G1 X88.626 Y80.95 E.09114
G1 X99.05 Y91.374 E.48898
G1 X99.05 Y88.626 E.09114
G1 X88.626 Y99.05 E.48898
G1 X83.698 Y99.05 E.16349
G1 X80.95 Y96.302 E.12889
G1 X80.95 Y99.05 E.09114
G1 X99.05 Y80.95 E.84908
G1 X96.302 Y80.95 E.09114
G1 X99.05 Y83.698 E.12889
G1 X99.05 Y85.326 E.05401
; CHANGE_LAYER
; Z_HEIGHT: 5.2
; LAYER_HEIGHT: 0.2
; WIPE_START
G1 F15476.087
G1 X99.05 Y83.698 E-.61876
G1 X98.787 Y83.435 E-.14124
; WIPE_END
G1 E-.04 F1800
; layer num/total_layer_count: 26/100
; update layer progress
M73 L26
M991 S0 P25 ;notify layer change
; OBJECT_ID: 15
M204 S10000
G17
G3 Z5.4 I-1.216 J.047 P1  F42000
G1 X99.398 Y99.398 Z5.4
G1 Z5.2
G1 E.8 F1800
; FEATURE: Inner wall
G1 F3683
M204 S6000
G1 X80.602 Y99.398 E.62349
G1 X80.602 Y80.602 E.62349
G1 X99.398 Y80.602 E.62349
G1 X99.398 Y99.338 E.6215
M204 S250
G1 X99.79 Y99.79 F42000
; FEATURE: Outer wall
; LINE_WIDTH: 0.42
G1 F3683
M204 S5000
G1 X80.21 Y99.79 E.60164
G1 X80.21 Y80.21 E.60164
G1 X99.79 Y80.21 E.60164
G1 X99.79 Y99.73 E.5998
; WIPE_START
G1 F12000
M204 S6000
G1 X97.79 Y99.736 E-.76
; WIPE_END
G1 E-.04 F1800
M204 S10000
G17
G3 Z5.6 I1.217 J0 P1  F42000
;===================== date: 20250206 =====================

; don't support timelapse gcode in spiral_mode and by object sequence for I3 structure printer
; SKIPPABLE_START
; SKIPTYPE: timelapse
M622.1 S1 ; for prev firmware, default turned on
M1002 judge_flag timelapse_record_flag
M622 J1
G92 E0
G1 Z5.6
G1 X0 Y90 F18000 ; move to safe pos
G1 X-13.0 F3000 ; move to safe pos
M400
M1004 S5 P1  ; external shutter
M400 P300
M971 S11 C11 O0
G92 E0
G1 X0 F18000
M623

; SKIPTYPE: head_wrap_detect
M622.1 S1
M1002 judge_flag g39_3rd_layer_detect_flag
M622 J1
    ; enable nozzle clog detect at 3rd layer
    


    M622.1 S1
    M1002 judge_flag g39_detection_flag
    M622 J1
      
        M622.1 S0
        M1002 judge_flag g39_mass_exceed_flag
        M622 J1
        
            G392 S0
            M400
            G90
            M83
            M204 S5000
            G0 Z5.6 F4000
            G39.3 S1
            G0 Z5.6 F4000
            G392 S0
          
        M623
    
    M623
M623
; SKIPPABLE_END




G1 X99.05 Y85.326 F42000
G1 Z5.2
G1 E.8 F1800
; FEATURE: Sparse infill
; LINE_WIDTH: 0.45
G1 F3683
M204 S6000
G1 X99.05 Y83.698 E.05401
G1 X96.302 Y80.95 E.12889
G1 X99.05 Y80.95 E.09114
G1 X80.95 Y99.05 E.84908
G1 X80.95 Y96.302 E.09114
G1 X83.698 Y99.05 E.12889
G1 X88.626 Y99.05 E.16349
G1 X99.05 Y88.626 E.48898
G1 X99.05 Y91.374 E.09114
G1 X88.626 Y80.95 E.48898
G1 X91.374 Y80.95 E.09114
G1 X80.95 Y91.374 E.48898
G1 X80.95 Y88.626 E.09114
G1 X91.374 Y99.05 E.48898
G1 X96.302 Y99.05 E.16349
G1 X99.05 Y96.302 E.12889
G1 X99.05 Y99.05 E.09114
G1 X80.95 Y80.95 E.84908
G1 X83.698 Y80.95 E.09114
G1 X80.95 Y83.698 E.12889
G1 X80.95 Y85.326 E.05401
; CHANGE_LAYER
; Z_HEIGHT: 5.4
; LAYER_HEIGHT: 0.2
; WIPE_START
G1 F15476.087
G1 X80.95 Y83.698 E-.61876
M73 P49 R9
G1 X81.213 Y83.435 E-.14124
; WIPE_END
G1 E-.04 F1800
; layer num/total_layer_count: 27/100
; update layer progress
M73 L27
M991 S0 P26 ;notify layer change
; OBJECT_ID: 15
M204 S10000
G17
G3 Z5.6 I-.803 J.915 P1  F42000
G1 X99.398 Y99.398 Z5.6
G1 Z5.4
G1 E.8 F1800
; FEATURE: Inner wall
G1 F3673
M204 S6000
G1 X80.602 Y99.398 E.62349
G1 X80.602 Y80.602 E.62349
G1 X99.398 Y80.602 E.62349
G1 X99.398 Y99.338 E.6215
M204 S250
G1 X99.79 Y99.79 F42000
; FEATURE: Outer wall
; LINE_WIDTH: 0.42
G1 F3673
M204 S5000
G1 X80.21 Y99.79 E.60164
G1 X80.21 Y80.21 E.60164
G1 X99.79 Y80.21 E.60164
G1 X99.79 Y99.73 E.5998
; WIPE_START
G1 F12000
M204 S6000
G1 X97.79 Y99.736 E-.76
; WIPE_END
G1 E-.04 F1800
M204 S10000
G17
G3 Z5.8 I1.217 J0 P1  F42000
;===================== date: 20250206 =====================

; don't support timelapse gcode in spiral_mode and by object sequence for I3 structure printer
; SKIPPABLE_START
; SKIPTYPE: timelapse
M622.1 S1 ; for prev firmware, default turned on
M1002 judge_flag timelapse_record_flag
M622 J1
G92 E0
G1 Z5.8
G1 X0 Y90 F18000 ; move to safe pos
G1 X-13.0 F3000 ; move to safe pos
M400
M1004 S5 P1  ; external shutter
M400 P300
M971 S11 C11 O0
G92 E0
G1 X0 F18000
M623

; SKIPTYPE: head_wrap_detect
M622.1 S1
M1002 judge_flag g39_3rd_layer_detect_flag
M622 J1
    ; enable nozzle clog detect at 3rd layer
    


    M622.1 S1
    M1002 judge_flag g39_detection_flag
    M622 J1
      
        M622.1 S0
        M1002 judge_flag g39_mass_exceed_flag
        M622 J1
        
            G392 S0
            M400
            G90
            M83
            M204 S5000
            G0 Z5.8 F4000
            G39.3 S1
            G0 Z5.8 F4000
            G392 S0
          
        M623
    
    M623
M623
; SKIPPABLE_END




G1 X80.95 Y85.326 F42000
G1 Z5.4
G1 E.8 F1800
; FEATURE: Sparse infill
; LINE_WIDTH: 0.45
G1 F3673
M204 S6000
G1 X80.95 Y83.698 E.05401
G1 X83.698 Y80.95 E.12889
G1 X80.95 Y80.95 E.09114
G1 X99.05 Y99.05 E.84908
G1 X99.05 Y96.302 E.09114
G1 X96.302 Y99.05 E.12889
G1 X91.374 Y99.05 E.16349
G1 X80.95 Y88.626 E.48898
G1 X80.95 Y91.374 E.09114
G1 X91.374 Y80.95 E.48898
G1 X88.626 Y80.95 E.09114
G1 X99.05 Y91.374 E.48898
G1 X99.05 Y88.626 E.09114
G1 X88.626 Y99.05 E.48898
G1 X83.698 Y99.05 E.16349
G1 X80.95 Y96.302 E.12889
G1 X80.95 Y99.05 E.09114
G1 X99.05 Y80.95 E.84908
G1 X96.302 Y80.95 E.09114
G1 X99.05 Y83.698 E.12889
G1 X99.05 Y85.326 E.05401
; CHANGE_LAYER
; Z_HEIGHT: 5.6
; LAYER_HEIGHT: 0.2
; WIPE_START
G1 F15476.087
G1 X99.05 Y83.698 E-.61876
G1 X98.787 Y83.435 E-.14124
; WIPE_END
G1 E-.04 F1800
; layer num/total_layer_count: 28/100
; update layer progress
M73 L28
M991 S0 P27 ;notify layer change
; OBJECT_ID: 15
M204 S10000
G17
G3 Z5.8 I-1.216 J.047 P1  F42000
G1 X99.398 Y99.398 Z5.8
G1 Z5.6
G1 E.8 F1800
; FEATURE: Inner wall
G1 F3683
M204 S6000
G1 X80.602 Y99.398 E.62349
G1 X80.602 Y80.602 E.62349
G1 X99.398 Y80.602 E.62349
G1 X99.398 Y99.338 E.6215
M204 S250
G1 X99.79 Y99.79 F42000
; FEATURE: Outer wall
; LINE_WIDTH: 0.42
G1 F3683
M204 S5000
G1 X80.21 Y99.79 E.60164
G1 X80.21 Y80.21 E.60164
G1 X99.79 Y80.21 E.60164
G1 X99.79 Y99.73 E.5998
; WIPE_START
G1 F12000
M204 S6000
G1 X97.79 Y99.736 E-.76
; WIPE_END
G1 E-.04 F1800
M204 S10000
G17
G3 Z6 I1.217 J0 P1  F42000
;===================== date: 20250206 =====================

; don't support timelapse gcode in spiral_mode and by object sequence for I3 structure printer
; SKIPPABLE_START
; SKIPTYPE: timelapse
M622.1 S1 ; for prev firmware, default turned on
M1002 judge_flag timelapse_record_flag
M622 J1
G92 E0
G1 Z6
G1 X0 Y90 F18000 ; move to safe pos
G1 X-13.0 F3000 ; move to safe pos
M400
M1004 S5 P1  ; external shutter
M400 P300
M971 S11 C11 O0
G92 E0
G1 X0 F18000
M623

; SKIPTYPE: head_wrap_detect
M622.1 S1
M1002 judge_flag g39_3rd_layer_detect_flag
M622 J1
    ; enable nozzle clog detect at 3rd layer
    


    M622.1 S1
    M1002 judge_flag g39_detection_flag
    M622 J1
      
        M622.1 S0
        M1002 judge_flag g39_mass_exceed_flag
        M622 J1
        
            G392 S0
            M400
            G90
            M83
            M204 S5000
            G0 Z6 F4000
            G39.3 S1
            G0 Z6 F4000
            G392 S0
          
        M623
    
    M623
M623
; SKIPPABLE_END




G1 X99.05 Y85.326 F42000
G1 Z5.6
G1 E.8 F1800
; FEATURE: Sparse infill
; LINE_WIDTH: 0.45
G1 F3683
M204 S6000
G1 X99.05 Y83.698 E.05401
G1 X96.302 Y80.95 E.12889
G1 X99.05 Y80.95 E.09114
G1 X80.95 Y99.05 E.84908
G1 X80.95 Y96.302 E.09114
G1 X83.698 Y99.05 E.12889
G1 X88.626 Y99.05 E.16349
G1 X99.05 Y88.626 E.48898
G1 X99.05 Y91.374 E.09114
G1 X88.626 Y80.95 E.48898
M73 P50 R9
G1 X91.374 Y80.95 E.09114
G1 X80.95 Y91.374 E.48898
G1 X80.95 Y88.626 E.09114
G1 X91.374 Y99.05 E.48898
G1 X96.302 Y99.05 E.16349
G1 X99.05 Y96.302 E.12889
G1 X99.05 Y99.05 E.09114
G1 X80.95 Y80.95 E.84908
G1 X83.698 Y80.95 E.09114
G1 X80.95 Y83.698 E.12889
G1 X80.95 Y85.326 E.05401
; CHANGE_LAYER
; Z_HEIGHT: 5.8
; LAYER_HEIGHT: 0.2
; WIPE_START
G1 F15476.087
G1 X80.95 Y83.698 E-.61876
G1 X81.213 Y83.435 E-.14124
; WIPE_END
G1 E-.04 F1800
; layer num/total_layer_count: 29/100
; update layer progress
M73 L29
M991 S0 P28 ;notify layer change
; OBJECT_ID: 15
M204 S10000
G17
G3 Z6 I-.803 J.915 P1  F42000
G1 X99.398 Y99.398 Z6
G1 Z5.8
G1 E.8 F1800
; FEATURE: Inner wall
G1 F3673
M204 S6000
G1 X80.602 Y99.398 E.62349
G1 X80.602 Y80.602 E.62349
G1 X99.398 Y80.602 E.62349
G1 X99.398 Y99.338 E.6215
M204 S250
G1 X99.79 Y99.79 F42000
; FEATURE: Outer wall
; LINE_WIDTH: 0.42
G1 F3673
M204 S5000
G1 X80.21 Y99.79 E.60164
G1 X80.21 Y80.21 E.60164
G1 X99.79 Y80.21 E.60164
G1 X99.79 Y99.73 E.5998
; WIPE_START
G1 F12000
M204 S6000
G1 X97.79 Y99.736 E-.76
; WIPE_END
G1 E-.04 F1800
M204 S10000
G17
G3 Z6.2 I1.217 J0 P1  F42000
;===================== date: 20250206 =====================

; don't support timelapse gcode in spiral_mode and by object sequence for I3 structure printer
; SKIPPABLE_START
; SKIPTYPE: timelapse
M622.1 S1 ; for prev firmware, default turned on
M1002 judge_flag timelapse_record_flag
M622 J1
G92 E0
G1 Z6.2
G1 X0 Y90 F18000 ; move to safe pos
G1 X-13.0 F3000 ; move to safe pos
M400
M1004 S5 P1  ; external shutter
M400 P300
M971 S11 C11 O0
G92 E0
G1 X0 F18000
M623

; SKIPTYPE: head_wrap_detect
M622.1 S1
M1002 judge_flag g39_3rd_layer_detect_flag
M622 J1
    ; enable nozzle clog detect at 3rd layer
    


    M622.1 S1
    M1002 judge_flag g39_detection_flag
    M622 J1
      
        M622.1 S0
        M1002 judge_flag g39_mass_exceed_flag
        M622 J1
        
            G392 S0
            M400
            G90
            M83
            M204 S5000
            G0 Z6.2 F4000
            G39.3 S1
            G0 Z6.2 F4000
            G392 S0
          
        M623
    
    M623
M623
; SKIPPABLE_END




G1 X80.95 Y85.326 F42000
G1 Z5.8
G1 E.8 F1800
; FEATURE: Sparse infill
; LINE_WIDTH: 0.45
G1 F3673
M204 S6000
G1 X80.95 Y83.698 E.05401
G1 X83.698 Y80.95 E.12889
G1 X80.95 Y80.95 E.09114
G1 X99.05 Y99.05 E.84908
G1 X99.05 Y96.302 E.09114
G1 X96.302 Y99.05 E.12889
G1 X91.374 Y99.05 E.16349
G1 X80.95 Y88.626 E.48898
G1 X80.95 Y91.374 E.09114
G1 X91.374 Y80.95 E.48898
G1 X88.626 Y80.95 E.09114
G1 X99.05 Y91.374 E.48898
G1 X99.05 Y88.626 E.09114
G1 X88.626 Y99.05 E.48898
G1 X83.698 Y99.05 E.16349
G1 X80.95 Y96.302 E.12889
G1 X80.95 Y99.05 E.09114
G1 X99.05 Y80.95 E.84908
G1 X96.302 Y80.95 E.09114
G1 X99.05 Y83.698 E.12889
G1 X99.05 Y85.326 E.05401
; CHANGE_LAYER
; Z_HEIGHT: 6
; LAYER_HEIGHT: 0.2
; WIPE_START
G1 F15476.087
G1 X99.05 Y83.698 E-.61876
G1 X98.787 Y83.435 E-.14124
; WIPE_END
G1 E-.04 F1800
; layer num/total_layer_count: 30/100
; update layer progress
M73 L30
M991 S0 P29 ;notify layer change
; OBJECT_ID: 15
M204 S10000
G17
G3 Z6.2 I-1.216 J.047 P1  F42000
G1 X99.398 Y99.398 Z6.2
G1 Z6
G1 E.8 F1800
; FEATURE: Inner wall
G1 F3683
M204 S6000
G1 X80.602 Y99.398 E.62349
G1 X80.602 Y80.602 E.62349
G1 X99.398 Y80.602 E.62349
G1 X99.398 Y99.338 E.6215
M204 S250
G1 X99.79 Y99.79 F42000
; FEATURE: Outer wall
; LINE_WIDTH: 0.42
G1 F3683
M204 S5000
G1 X80.21 Y99.79 E.60164
G1 X80.21 Y80.21 E.60164
G1 X99.79 Y80.21 E.60164
G1 X99.79 Y99.73 E.5998
; WIPE_START
G1 F12000
M204 S6000
G1 X97.79 Y99.736 E-.76
; WIPE_END
M73 P51 R9
G1 E-.04 F1800
M204 S10000
G17
G3 Z6.4 I1.217 J0 P1  F42000
;===================== date: 20250206 =====================

; don't support timelapse gcode in spiral_mode and by object sequence for I3 structure printer
; SKIPPABLE_START
; SKIPTYPE: timelapse
M622.1 S1 ; for prev firmware, default turned on
M1002 judge_flag timelapse_record_flag
M622 J1
G92 E0
G1 Z6.4
G1 X0 Y90 F18000 ; move to safe pos
G1 X-13.0 F3000 ; move to safe pos
M400
M1004 S5 P1  ; external shutter
M400 P300
M971 S11 C11 O0
G92 E0
G1 X0 F18000
M623

; SKIPTYPE: head_wrap_detect
M622.1 S1
M1002 judge_flag g39_3rd_layer_detect_flag
M622 J1
    ; enable nozzle clog detect at 3rd layer
    


    M622.1 S1
    M1002 judge_flag g39_detection_flag
    M622 J1
      
        M622.1 S0
        M1002 judge_flag g39_mass_exceed_flag
        M622 J1
        
            G392 S0
            M400
            G90
            M83
            M204 S5000
            G0 Z6.4 F4000
            G39.3 S1
            G0 Z6.4 F4000
            G392 S0
          
        M623
    
    M623
M623
; SKIPPABLE_END




G1 X99.05 Y85.326 F42000
G1 Z6
G1 E.8 F1800
; FEATURE: Sparse infill
; LINE_WIDTH: 0.45
G1 F3683
M204 S6000
G1 X99.05 Y83.698 E.05401
G1 X96.302 Y80.95 E.12889
G1 X99.05 Y80.95 E.09114
G1 X80.95 Y99.05 E.84908
G1 X80.95 Y96.302 E.09114
G1 X83.698 Y99.05 E.12889
G1 X88.626 Y99.05 E.16349
G1 X99.05 Y88.626 E.48898
G1 X99.05 Y91.374 E.09114
G1 X88.626 Y80.95 E.48898
G1 X91.374 Y80.95 E.09114
G1 X80.95 Y91.374 E.48898
G1 X80.95 Y88.626 E.09114
G1 X91.374 Y99.05 E.48898
G1 X96.302 Y99.05 E.16349
G1 X99.05 Y96.302 E.12889
G1 X99.05 Y99.05 E.09114
G1 X80.95 Y80.95 E.84908
G1 X83.698 Y80.95 E.09114
G1 X80.95 Y83.698 E.12889
G1 X80.95 Y85.326 E.05401
; CHANGE_LAYER
; Z_HEIGHT: 6.2
; LAYER_HEIGHT: 0.2
; WIPE_START
G1 F15476.087
G1 X80.95 Y83.698 E-.61876
G1 X81.213 Y83.435 E-.14124
; WIPE_END
G1 E-.04 F1800
; layer num/total_layer_count: 31/100
; update layer progress
M73 L31
M991 S0 P30 ;notify layer change
; OBJECT_ID: 15
M204 S10000
G17
G3 Z6.4 I-.803 J.915 P1  F42000
G1 X99.398 Y99.398 Z6.4
G1 Z6.2
G1 E.8 F1800
; FEATURE: Inner wall
G1 F3673
M204 S6000
G1 X80.602 Y99.398 E.62349
G1 X80.602 Y80.602 E.62349
G1 X99.398 Y80.602 E.62349
G1 X99.398 Y99.338 E.6215
M204 S250
G1 X99.79 Y99.79 F42000
; FEATURE: Outer wall
; LINE_WIDTH: 0.42
G1 F3673
M204 S5000
G1 X80.21 Y99.79 E.60164
G1 X80.21 Y80.21 E.60164
G1 X99.79 Y80.21 E.60164
G1 X99.79 Y99.73 E.5998
; WIPE_START
G1 F12000
M204 S6000
G1 X97.79 Y99.736 E-.76
; WIPE_END
G1 E-.04 F1800
M204 S10000
G17
G3 Z6.6 I1.217 J0 P1  F42000
;===================== date: 20250206 =====================

; don't support timelapse gcode in spiral_mode and by object sequence for I3 structure printer
; SKIPPABLE_START
; SKIPTYPE: timelapse
M622.1 S1 ; for prev firmware, default turned on
M1002 judge_flag timelapse_record_flag
M622 J1
G92 E0
G1 Z6.6
G1 X0 Y90 F18000 ; move to safe pos
G1 X-13.0 F3000 ; move to safe pos
M400
M1004 S5 P1  ; external shutter
M400 P300
M971 S11 C11 O0
G92 E0
G1 X0 F18000
M623

; SKIPTYPE: head_wrap_detect
M622.1 S1
M1002 judge_flag g39_3rd_layer_detect_flag
M622 J1
    ; enable nozzle clog detect at 3rd layer
    


    M622.1 S1
    M1002 judge_flag g39_detection_flag
    M622 J1
      
        M622.1 S0
        M1002 judge_flag g39_mass_exceed_flag
        M622 J1
        
            G392 S0
            M400
            G90
            M83
            M204 S5000
            G0 Z6.6 F4000
            G39.3 S1
            G0 Z6.6 F4000
            G392 S0
          
        M623
    
    M623
M623
; SKIPPABLE_END




G1 X80.95 Y85.326 F42000
G1 Z6.2
G1 E.8 F1800
; FEATURE: Sparse infill
; LINE_WIDTH: 0.45
G1 F3673
M204 S6000
G1 X80.95 Y83.698 E.05401
G1 X83.698 Y80.95 E.12889
G1 X80.95 Y80.95 E.09114
G1 X99.05 Y99.05 E.84908
G1 X99.05 Y96.302 E.09114
G1 X96.302 Y99.05 E.12889
G1 X91.374 Y99.05 E.16349
G1 X80.95 Y88.626 E.48898
G1 X80.95 Y91.374 E.09114
G1 X91.374 Y80.95 E.48898
G1 X88.626 Y80.95 E.09114
G1 X99.05 Y91.374 E.48898
G1 X99.05 Y88.626 E.09114
G1 X88.626 Y99.05 E.48898
G1 X83.698 Y99.05 E.16349
G1 X80.95 Y96.302 E.12889
G1 X80.95 Y99.05 E.09114
G1 X99.05 Y80.95 E.84908
G1 X96.302 Y80.95 E.09114
G1 X99.05 Y83.698 E.12889
G1 X99.05 Y85.326 E.05401
; CHANGE_LAYER
; Z_HEIGHT: 6.4
; LAYER_HEIGHT: 0.2
; WIPE_START
G1 F15476.087
M73 P52 R9
G1 X99.05 Y83.698 E-.61876
G1 X98.787 Y83.435 E-.14124
; WIPE_END
G1 E-.04 F1800
; layer num/total_layer_count: 32/100
; update layer progress
M73 L32
M991 S0 P31 ;notify layer change
; OBJECT_ID: 15
M204 S10000
G17
G3 Z6.6 I-1.216 J.047 P1  F42000
G1 X99.398 Y99.398 Z6.6
G1 Z6.4
G1 E.8 F1800
; FEATURE: Inner wall
G1 F3683
M204 S6000
G1 X80.602 Y99.398 E.62349
G1 X80.602 Y80.602 E.62349
G1 X99.398 Y80.602 E.62349
G1 X99.398 Y99.338 E.6215
M204 S250
G1 X99.79 Y99.79 F42000
; FEATURE: Outer wall
; LINE_WIDTH: 0.42
G1 F3683
M204 S5000
G1 X80.21 Y99.79 E.60164
G1 X80.21 Y80.21 E.60164
G1 X99.79 Y80.21 E.60164
G1 X99.79 Y99.73 E.5998
; WIPE_START
G1 F12000
M204 S6000
G1 X97.79 Y99.736 E-.76
; WIPE_END
G1 E-.04 F1800
M204 S10000
G17
M73 P52 R8
G3 Z6.8 I1.217 J0 P1  F42000
;===================== date: 20250206 =====================

; don't support timelapse gcode in spiral_mode and by object sequence for I3 structure printer
; SKIPPABLE_START
; SKIPTYPE: timelapse
M622.1 S1 ; for prev firmware, default turned on
M1002 judge_flag timelapse_record_flag
M622 J1
G92 E0
G1 Z6.8
G1 X0 Y90 F18000 ; move to safe pos
G1 X-13.0 F3000 ; move to safe pos
M400
M1004 S5 P1  ; external shutter
M400 P300
M971 S11 C11 O0
G92 E0
G1 X0 F18000
M623

; SKIPTYPE: head_wrap_detect
M622.1 S1
M1002 judge_flag g39_3rd_layer_detect_flag
M622 J1
    ; enable nozzle clog detect at 3rd layer
    


    M622.1 S1
    M1002 judge_flag g39_detection_flag
    M622 J1
      
        M622.1 S0
        M1002 judge_flag g39_mass_exceed_flag
        M622 J1
        
            G392 S0
            M400
            G90
            M83
            M204 S5000
            G0 Z6.8 F4000
            G39.3 S1
            G0 Z6.8 F4000
            G392 S0
          
        M623
    
    M623
M623
; SKIPPABLE_END




G1 X99.05 Y85.326 F42000
G1 Z6.4
G1 E.8 F1800
; FEATURE: Sparse infill
; LINE_WIDTH: 0.45
G1 F3683
M204 S6000
G1 X99.05 Y83.698 E.05401
G1 X96.302 Y80.95 E.12889
G1 X99.05 Y80.95 E.09114
G1 X80.95 Y99.05 E.84908
G1 X80.95 Y96.302 E.09114
G1 X83.698 Y99.05 E.12889
G1 X88.626 Y99.05 E.16349
G1 X99.05 Y88.626 E.48898
G1 X99.05 Y91.374 E.09114
G1 X88.626 Y80.95 E.48898
G1 X91.374 Y80.95 E.09114
G1 X80.95 Y91.374 E.48898
G1 X80.95 Y88.626 E.09114
G1 X91.374 Y99.05 E.48898
G1 X96.302 Y99.05 E.16349
G1 X99.05 Y96.302 E.12889
G1 X99.05 Y99.05 E.09114
G1 X80.95 Y80.95 E.84908
G1 X83.698 Y80.95 E.09114
G1 X80.95 Y83.698 E.12889
G1 X80.95 Y85.326 E.05401
; CHANGE_LAYER
; Z_HEIGHT: 6.6
; LAYER_HEIGHT: 0.2
; WIPE_START
G1 F15476.087
G1 X80.95 Y83.698 E-.61876
G1 X81.213 Y83.435 E-.14124
; WIPE_END
G1 E-.04 F1800
; layer num/total_layer_count: 33/100
; update layer progress
M73 L33
M991 S0 P32 ;notify layer change
; OBJECT_ID: 15
M204 S10000
G17
G3 Z6.8 I-.803 J.915 P1  F42000
G1 X99.398 Y99.398 Z6.8
G1 Z6.6
G1 E.8 F1800
; FEATURE: Inner wall
G1 F3673
M204 S6000
G1 X80.602 Y99.398 E.62349
G1 X80.602 Y80.602 E.62349
G1 X99.398 Y80.602 E.62349
G1 X99.398 Y99.338 E.6215
M204 S250
G1 X99.79 Y99.79 F42000
; FEATURE: Outer wall
; LINE_WIDTH: 0.42
G1 F3673
M204 S5000
G1 X80.21 Y99.79 E.60164
G1 X80.21 Y80.21 E.60164
G1 X99.79 Y80.21 E.60164
G1 X99.79 Y99.73 E.5998
; WIPE_START
G1 F12000
M204 S6000
G1 X97.79 Y99.736 E-.76
; WIPE_END
G1 E-.04 F1800
M204 S10000
G17
G3 Z7 I1.217 J0 P1  F42000
;===================== date: 20250206 =====================

; don't support timelapse gcode in spiral_mode and by object sequence for I3 structure printer
; SKIPPABLE_START
; SKIPTYPE: timelapse
M622.1 S1 ; for prev firmware, default turned on
M1002 judge_flag timelapse_record_flag
M622 J1
G92 E0
G1 Z7
G1 X0 Y90 F18000 ; move to safe pos
G1 X-13.0 F3000 ; move to safe pos
M400
M1004 S5 P1  ; external shutter
M400 P300
M971 S11 C11 O0
G92 E0
G1 X0 F18000
M623

; SKIPTYPE: head_wrap_detect
M622.1 S1
M1002 judge_flag g39_3rd_layer_detect_flag
M622 J1
    ; enable nozzle clog detect at 3rd layer
    


    M622.1 S1
    M1002 judge_flag g39_detection_flag
    M622 J1
      
        M622.1 S0
        M1002 judge_flag g39_mass_exceed_flag
        M622 J1
        
            G392 S0
            M400
            G90
            M83
            M204 S5000
            G0 Z7 F4000
            G39.3 S1
            G0 Z7 F4000
            G392 S0
          
        M623
    
    M623
M623
; SKIPPABLE_END




G1 X80.95 Y85.326 F42000
G1 Z6.6
G1 E.8 F1800
; FEATURE: Sparse infill
; LINE_WIDTH: 0.45
G1 F3673
M204 S6000
G1 X80.95 Y83.698 E.05401
G1 X83.698 Y80.95 E.12889
G1 X80.95 Y80.95 E.09114
G1 X99.05 Y99.05 E.84908
G1 X99.05 Y96.302 E.09114
G1 X96.302 Y99.05 E.12889
G1 X91.374 Y99.05 E.16349
G1 X80.95 Y88.626 E.48898
G1 X80.95 Y91.374 E.09114
G1 X91.374 Y80.95 E.48898
G1 X88.626 Y80.95 E.09114
G1 X99.05 Y91.374 E.48898
M73 P53 R8
G1 X99.05 Y88.626 E.09114
G1 X88.626 Y99.05 E.48898
G1 X83.698 Y99.05 E.16349
G1 X80.95 Y96.302 E.12889
G1 X80.95 Y99.05 E.09114
G1 X99.05 Y80.95 E.84908
G1 X96.302 Y80.95 E.09114
G1 X99.05 Y83.698 E.12889
G1 X99.05 Y85.326 E.05401
; CHANGE_LAYER
; Z_HEIGHT: 6.8
; LAYER_HEIGHT: 0.2
; WIPE_START
G1 F15476.087
G1 X99.05 Y83.698 E-.61876
G1 X98.787 Y83.435 E-.14124
; WIPE_END
G1 E-.04 F1800
; layer num/total_layer_count: 34/100
; update layer progress
M73 L34
M991 S0 P33 ;notify layer change
; OBJECT_ID: 15
M204 S10000
G17
G3 Z7 I-1.216 J.047 P1  F42000
G1 X99.398 Y99.398 Z7
G1 Z6.8
G1 E.8 F1800
; FEATURE: Inner wall
G1 F3683
M204 S6000
G1 X80.602 Y99.398 E.62349
G1 X80.602 Y80.602 E.62349
G1 X99.398 Y80.602 E.62349
G1 X99.398 Y99.338 E.6215
M204 S250
G1 X99.79 Y99.79 F42000
; FEATURE: Outer wall
; LINE_WIDTH: 0.42
G1 F3683
M204 S5000
G1 X80.21 Y99.79 E.60164
G1 X80.21 Y80.21 E.60164
G1 X99.79 Y80.21 E.60164
G1 X99.79 Y99.73 E.5998
; WIPE_START
G1 F12000
M204 S6000
G1 X97.79 Y99.736 E-.76
; WIPE_END
G1 E-.04 F1800
M204 S10000
G17
G3 Z7.2 I1.217 J0 P1  F42000
;===================== date: 20250206 =====================

; don't support timelapse gcode in spiral_mode and by object sequence for I3 structure printer
; SKIPPABLE_START
; SKIPTYPE: timelapse
M622.1 S1 ; for prev firmware, default turned on
M1002 judge_flag timelapse_record_flag
M622 J1
G92 E0
G1 Z7.2
G1 X0 Y90 F18000 ; move to safe pos
G1 X-13.0 F3000 ; move to safe pos
M400
M1004 S5 P1  ; external shutter
M400 P300
M971 S11 C11 O0
G92 E0
G1 X0 F18000
M623

; SKIPTYPE: head_wrap_detect
M622.1 S1
M1002 judge_flag g39_3rd_layer_detect_flag
M622 J1
    ; enable nozzle clog detect at 3rd layer
    


    M622.1 S1
    M1002 judge_flag g39_detection_flag
    M622 J1
      
        M622.1 S0
        M1002 judge_flag g39_mass_exceed_flag
        M622 J1
        
            G392 S0
            M400
            G90
            M83
            M204 S5000
            G0 Z7.2 F4000
            G39.3 S1
            G0 Z7.2 F4000
            G392 S0
          
        M623
    
    M623
M623
; SKIPPABLE_END




G1 X99.05 Y85.326 F42000
G1 Z6.8
G1 E.8 F1800
; FEATURE: Sparse infill
; LINE_WIDTH: 0.45
G1 F3683
M204 S6000
G1 X99.05 Y83.698 E.05401
G1 X96.302 Y80.95 E.12889
G1 X99.05 Y80.95 E.09114
G1 X80.95 Y99.05 E.84908
G1 X80.95 Y96.302 E.09114
G1 X83.698 Y99.05 E.12889
G1 X88.626 Y99.05 E.16349
G1 X99.05 Y88.626 E.48898
G1 X99.05 Y91.374 E.09114
G1 X88.626 Y80.95 E.48898
G1 X91.374 Y80.95 E.09114
G1 X80.95 Y91.374 E.48898
G1 X80.95 Y88.626 E.09114
G1 X91.374 Y99.05 E.48898
G1 X96.302 Y99.05 E.16349
G1 X99.05 Y96.302 E.12889
G1 X99.05 Y99.05 E.09114
G1 X80.95 Y80.95 E.84908
G1 X83.698 Y80.95 E.09114
G1 X80.95 Y83.698 E.12889
G1 X80.95 Y85.326 E.05401
; CHANGE_LAYER
; Z_HEIGHT: 7
; LAYER_HEIGHT: 0.2
; WIPE_START
G1 F15476.087
G1 X80.95 Y83.698 E-.61876
G1 X81.213 Y83.435 E-.14124
; WIPE_END
G1 E-.04 F1800
; layer num/total_layer_count: 35/100
; update layer progress
M73 L35
M991 S0 P34 ;notify layer change
; OBJECT_ID: 15
M204 S10000
G17
G3 Z7.2 I-.803 J.915 P1  F42000
G1 X99.398 Y99.398 Z7.2
G1 Z7
G1 E.8 F1800
; FEATURE: Inner wall
G1 F3673
M204 S6000
G1 X80.602 Y99.398 E.62349
G1 X80.602 Y80.602 E.62349
G1 X99.398 Y80.602 E.62349
G1 X99.398 Y99.338 E.6215
M204 S250
G1 X99.79 Y99.79 F42000
; FEATURE: Outer wall
; LINE_WIDTH: 0.42
G1 F3673
M204 S5000
G1 X80.21 Y99.79 E.60164
G1 X80.21 Y80.21 E.60164
G1 X99.79 Y80.21 E.60164
G1 X99.79 Y99.73 E.5998
; WIPE_START
G1 F12000
M204 S6000
G1 X97.79 Y99.736 E-.76
; WIPE_END
G1 E-.04 F1800
M204 S10000
G17
G3 Z7.4 I1.217 J0 P1  F42000
;===================== date: 20250206 =====================

; don't support timelapse gcode in spiral_mode and by object sequence for I3 structure printer
; SKIPPABLE_START
; SKIPTYPE: timelapse
M622.1 S1 ; for prev firmware, default turned on
M1002 judge_flag timelapse_record_flag
M622 J1
G92 E0
M73 P54 R8
G1 Z7.4
G1 X0 Y90 F18000 ; move to safe pos
G1 X-13.0 F3000 ; move to safe pos
M400
M1004 S5 P1  ; external shutter
M400 P300
M971 S11 C11 O0
G92 E0
G1 X0 F18000
M623

; SKIPTYPE: head_wrap_detect
M622.1 S1
M1002 judge_flag g39_3rd_layer_detect_flag
M622 J1
    ; enable nozzle clog detect at 3rd layer
    


    M622.1 S1
    M1002 judge_flag g39_detection_flag
    M622 J1
      
        M622.1 S0
        M1002 judge_flag g39_mass_exceed_flag
        M622 J1
        
            G392 S0
            M400
            G90
            M83
            M204 S5000
            G0 Z7.4 F4000
            G39.3 S1
            G0 Z7.4 F4000
            G392 S0
          
        M623
    
    M623
M623
; SKIPPABLE_END




G1 X80.95 Y85.326 F42000
G1 Z7
G1 E.8 F1800
; FEATURE: Sparse infill
; LINE_WIDTH: 0.45
G1 F3673
M204 S6000
G1 X80.95 Y83.698 E.05401
G1 X83.698 Y80.95 E.12889
G1 X80.95 Y80.95 E.09114
G1 X99.05 Y99.05 E.84908
G1 X99.05 Y96.302 E.09114
G1 X96.302 Y99.05 E.12889
G1 X91.374 Y99.05 E.16349
G1 X80.95 Y88.626 E.48898
G1 X80.95 Y91.374 E.09114
G1 X91.374 Y80.95 E.48898
G1 X88.626 Y80.95 E.09114
G1 X99.05 Y91.374 E.48898
G1 X99.05 Y88.626 E.09114
G1 X88.626 Y99.05 E.48898
G1 X83.698 Y99.05 E.16349
G1 X80.95 Y96.302 E.12889
G1 X80.95 Y99.05 E.09114
G1 X99.05 Y80.95 E.84908
G1 X96.302 Y80.95 E.09114
G1 X99.05 Y83.698 E.12889
G1 X99.05 Y85.326 E.05401
; CHANGE_LAYER
; Z_HEIGHT: 7.2
; LAYER_HEIGHT: 0.2
; WIPE_START
G1 F15476.087
G1 X99.05 Y83.698 E-.61876
G1 X98.787 Y83.435 E-.14124
; WIPE_END
G1 E-.04 F1800
; layer num/total_layer_count: 36/100
; update layer progress
M73 L36
M991 S0 P35 ;notify layer change
; OBJECT_ID: 15
M204 S10000
G17
G3 Z7.4 I-1.216 J.047 P1  F42000
G1 X99.398 Y99.398 Z7.4
G1 Z7.2
G1 E.8 F1800
; FEATURE: Inner wall
G1 F3683
M204 S6000
G1 X80.602 Y99.398 E.62349
G1 X80.602 Y80.602 E.62349
G1 X99.398 Y80.602 E.62349
G1 X99.398 Y99.338 E.6215
M204 S250
G1 X99.79 Y99.79 F42000
; FEATURE: Outer wall
; LINE_WIDTH: 0.42
G1 F3683
M204 S5000
G1 X80.21 Y99.79 E.60164
G1 X80.21 Y80.21 E.60164
G1 X99.79 Y80.21 E.60164
G1 X99.79 Y99.73 E.5998
; WIPE_START
G1 F12000
M204 S6000
G1 X97.79 Y99.736 E-.76
; WIPE_END
G1 E-.04 F1800
M204 S10000
G17
G3 Z7.6 I1.217 J0 P1  F42000
;===================== date: 20250206 =====================

; don't support timelapse gcode in spiral_mode and by object sequence for I3 structure printer
; SKIPPABLE_START
; SKIPTYPE: timelapse
M622.1 S1 ; for prev firmware, default turned on
M1002 judge_flag timelapse_record_flag
M622 J1
G92 E0
G1 Z7.6
G1 X0 Y90 F18000 ; move to safe pos
G1 X-13.0 F3000 ; move to safe pos
M400
M1004 S5 P1  ; external shutter
M400 P300
M971 S11 C11 O0
G92 E0
G1 X0 F18000
M623

; SKIPTYPE: head_wrap_detect
M622.1 S1
M1002 judge_flag g39_3rd_layer_detect_flag
M622 J1
    ; enable nozzle clog detect at 3rd layer
    


    M622.1 S1
    M1002 judge_flag g39_detection_flag
    M622 J1
      
        M622.1 S0
        M1002 judge_flag g39_mass_exceed_flag
        M622 J1
        
            G392 S0
            M400
            G90
            M83
            M204 S5000
            G0 Z7.6 F4000
            G39.3 S1
            G0 Z7.6 F4000
            G392 S0
          
        M623
    
    M623
M623
; SKIPPABLE_END




G1 X99.05 Y85.326 F42000
G1 Z7.2
G1 E.8 F1800
; FEATURE: Sparse infill
; LINE_WIDTH: 0.45
G1 F3683
M204 S6000
G1 X99.05 Y83.698 E.05401
G1 X96.302 Y80.95 E.12889
G1 X99.05 Y80.95 E.09114
G1 X80.95 Y99.05 E.84908
G1 X80.95 Y96.302 E.09114
G1 X83.698 Y99.05 E.12889
G1 X88.626 Y99.05 E.16349
G1 X99.05 Y88.626 E.48898
G1 X99.05 Y91.374 E.09114
G1 X88.626 Y80.95 E.48898
G1 X91.374 Y80.95 E.09114
G1 X80.95 Y91.374 E.48898
G1 X80.95 Y88.626 E.09114
G1 X91.374 Y99.05 E.48898
G1 X96.302 Y99.05 E.16349
G1 X99.05 Y96.302 E.12889
G1 X99.05 Y99.05 E.09114
G1 X80.95 Y80.95 E.84908
G1 X83.698 Y80.95 E.09114
G1 X80.95 Y83.698 E.12889
G1 X80.95 Y85.326 E.05401
; CHANGE_LAYER
; Z_HEIGHT: 7.4
; LAYER_HEIGHT: 0.2
; WIPE_START
G1 F15476.087
G1 X80.95 Y83.698 E-.61876
G1 X81.213 Y83.435 E-.14124
; WIPE_END
G1 E-.04 F1800
; layer num/total_layer_count: 37/100
; update layer progress
M73 L37
M991 S0 P36 ;notify layer change
; OBJECT_ID: 15
M204 S10000
G17
G3 Z7.6 I-.803 J.915 P1  F42000
G1 X99.398 Y99.398 Z7.6
G1 Z7.4
G1 E.8 F1800
; FEATURE: Inner wall
M73 P55 R8
G1 F3673
M204 S6000
G1 X80.602 Y99.398 E.62349
G1 X80.602 Y80.602 E.62349
G1 X99.398 Y80.602 E.62349
G1 X99.398 Y99.338 E.6215
M204 S250
G1 X99.79 Y99.79 F42000
; FEATURE: Outer wall
; LINE_WIDTH: 0.42
G1 F3673
M204 S5000
G1 X80.21 Y99.79 E.60164
G1 X80.21 Y80.21 E.60164
G1 X99.79 Y80.21 E.60164
G1 X99.79 Y99.73 E.5998
; WIPE_START
G1 F12000
M204 S6000
G1 X97.79 Y99.736 E-.76
; WIPE_END
G1 E-.04 F1800
M204 S10000
G17
G3 Z7.8 I1.217 J0 P1  F42000
;===================== date: 20250206 =====================

; don't support timelapse gcode in spiral_mode and by object sequence for I3 structure printer
; SKIPPABLE_START
; SKIPTYPE: timelapse
M622.1 S1 ; for prev firmware, default turned on
M1002 judge_flag timelapse_record_flag
M622 J1
G92 E0
G1 Z7.8
G1 X0 Y90 F18000 ; move to safe pos
G1 X-13.0 F3000 ; move to safe pos
M400
M1004 S5 P1  ; external shutter
M400 P300
M971 S11 C11 O0
G92 E0
G1 X0 F18000
M623

; SKIPTYPE: head_wrap_detect
M622.1 S1
M1002 judge_flag g39_3rd_layer_detect_flag
M622 J1
    ; enable nozzle clog detect at 3rd layer
    


    M622.1 S1
    M1002 judge_flag g39_detection_flag
    M622 J1
      
        M622.1 S0
        M1002 judge_flag g39_mass_exceed_flag
        M622 J1
        
            G392 S0
            M400
            G90
            M83
            M204 S5000
            G0 Z7.8 F4000
            G39.3 S1
            G0 Z7.8 F4000
            G392 S0
          
        M623
    
    M623
M623
; SKIPPABLE_END




G1 X80.95 Y85.326 F42000
G1 Z7.4
G1 E.8 F1800
; FEATURE: Sparse infill
; LINE_WIDTH: 0.45
G1 F3673
M204 S6000
G1 X80.95 Y83.698 E.05401
G1 X83.698 Y80.95 E.12889
G1 X80.95 Y80.95 E.09114
G1 X99.05 Y99.05 E.84908
G1 X99.05 Y96.302 E.09114
G1 X96.302 Y99.05 E.12889
G1 X91.374 Y99.05 E.16349
G1 X80.95 Y88.626 E.48898
G1 X80.95 Y91.374 E.09114
G1 X91.374 Y80.95 E.48898
G1 X88.626 Y80.95 E.09114
G1 X99.05 Y91.374 E.48898
G1 X99.05 Y88.626 E.09114
G1 X88.626 Y99.05 E.48898
G1 X83.698 Y99.05 E.16349
G1 X80.95 Y96.302 E.12889
G1 X80.95 Y99.05 E.09114
G1 X99.05 Y80.95 E.84908
G1 X96.302 Y80.95 E.09114
G1 X99.05 Y83.698 E.12889
G1 X99.05 Y85.326 E.05401
; CHANGE_LAYER
; Z_HEIGHT: 7.6
; LAYER_HEIGHT: 0.2
; WIPE_START
G1 F15476.087
G1 X99.05 Y83.698 E-.61876
G1 X98.787 Y83.435 E-.14124
; WIPE_END
G1 E-.04 F1800
; layer num/total_layer_count: 38/100
; update layer progress
M73 L38
M991 S0 P37 ;notify layer change
; OBJECT_ID: 15
M204 S10000
G17
G3 Z7.8 I-1.216 J.047 P1  F42000
G1 X99.398 Y99.398 Z7.8
G1 Z7.6
G1 E.8 F1800
; FEATURE: Inner wall
G1 F3683
M204 S6000
G1 X80.602 Y99.398 E.62349
G1 X80.602 Y80.602 E.62349
G1 X99.398 Y80.602 E.62349
G1 X99.398 Y99.338 E.6215
M204 S250
G1 X99.79 Y99.79 F42000
; FEATURE: Outer wall
; LINE_WIDTH: 0.42
G1 F3683
M204 S5000
G1 X80.21 Y99.79 E.60164
G1 X80.21 Y80.21 E.60164
G1 X99.79 Y80.21 E.60164
G1 X99.79 Y99.73 E.5998
; WIPE_START
G1 F12000
M204 S6000
G1 X97.79 Y99.736 E-.76
; WIPE_END
G1 E-.04 F1800
M204 S10000
G17
G3 Z8 I1.217 J0 P1  F42000
;===================== date: 20250206 =====================

; don't support timelapse gcode in spiral_mode and by object sequence for I3 structure printer
; SKIPPABLE_START
; SKIPTYPE: timelapse
M622.1 S1 ; for prev firmware, default turned on
M1002 judge_flag timelapse_record_flag
M622 J1
G92 E0
G1 Z8
G1 X0 Y90 F18000 ; move to safe pos
G1 X-13.0 F3000 ; move to safe pos
M400
M1004 S5 P1  ; external shutter
M400 P300
M971 S11 C11 O0
G92 E0
G1 X0 F18000
M623

; SKIPTYPE: head_wrap_detect
M622.1 S1
M1002 judge_flag g39_3rd_layer_detect_flag
M622 J1
    ; enable nozzle clog detect at 3rd layer
    


    M622.1 S1
    M1002 judge_flag g39_detection_flag
    M622 J1
      
        M622.1 S0
        M1002 judge_flag g39_mass_exceed_flag
        M622 J1
        
            G392 S0
            M400
            G90
            M83
            M204 S5000
            G0 Z8 F4000
            G39.3 S1
            G0 Z8 F4000
            G392 S0
          
        M623
    
    M623
M623
; SKIPPABLE_END




G1 X99.05 Y85.326 F42000
G1 Z7.6
G1 E.8 F1800
; FEATURE: Sparse infill
; LINE_WIDTH: 0.45
G1 F3683
M204 S6000
G1 X99.05 Y83.698 E.05401
G1 X96.302 Y80.95 E.12889
G1 X99.05 Y80.95 E.09114
G1 X80.95 Y99.05 E.84908
G1 X80.95 Y96.302 E.09114
G1 X83.698 Y99.05 E.12889
G1 X88.626 Y99.05 E.16349
G1 X99.05 Y88.626 E.48898
M73 P56 R8
G1 X99.05 Y91.374 E.09114
G1 X88.626 Y80.95 E.48898
G1 X91.374 Y80.95 E.09114
G1 X80.95 Y91.374 E.48898
G1 X80.95 Y88.626 E.09114
G1 X91.374 Y99.05 E.48898
G1 X96.302 Y99.05 E.16349
G1 X99.05 Y96.302 E.12889
G1 X99.05 Y99.05 E.09114
G1 X80.95 Y80.95 E.84908
G1 X83.698 Y80.95 E.09114
G1 X80.95 Y83.698 E.12889
G1 X80.95 Y85.326 E.05401
; CHANGE_LAYER
; Z_HEIGHT: 7.8
; LAYER_HEIGHT: 0.2
; WIPE_START
G1 F15476.087
G1 X80.95 Y83.698 E-.61876
G1 X81.213 Y83.435 E-.14124
; WIPE_END
G1 E-.04 F1800
; layer num/total_layer_count: 39/100
; update layer progress
M73 L39
M991 S0 P38 ;notify layer change
; OBJECT_ID: 15
M204 S10000
G17
G3 Z8 I-.803 J.915 P1  F42000
G1 X99.398 Y99.398 Z8
G1 Z7.8
G1 E.8 F1800
; FEATURE: Inner wall
G1 F3673
M204 S6000
G1 X80.602 Y99.398 E.62349
G1 X80.602 Y80.602 E.62349
G1 X99.398 Y80.602 E.62349
G1 X99.398 Y99.338 E.6215
M204 S250
G1 X99.79 Y99.79 F42000
; FEATURE: Outer wall
; LINE_WIDTH: 0.42
G1 F3673
M204 S5000
G1 X80.21 Y99.79 E.60164
G1 X80.21 Y80.21 E.60164
G1 X99.79 Y80.21 E.60164
G1 X99.79 Y99.73 E.5998
; WIPE_START
G1 F12000
M204 S6000
G1 X97.79 Y99.736 E-.76
; WIPE_END
G1 E-.04 F1800
M204 S10000
G17
G3 Z8.2 I1.217 J0 P1  F42000
;===================== date: 20250206 =====================

; don't support timelapse gcode in spiral_mode and by object sequence for I3 structure printer
; SKIPPABLE_START
; SKIPTYPE: timelapse
M622.1 S1 ; for prev firmware, default turned on
M1002 judge_flag timelapse_record_flag
M622 J1
G92 E0
G1 Z8.2
G1 X0 Y90 F18000 ; move to safe pos
G1 X-13.0 F3000 ; move to safe pos
M400
M1004 S5 P1  ; external shutter
M400 P300
M971 S11 C11 O0
G92 E0
G1 X0 F18000
M623

; SKIPTYPE: head_wrap_detect
M622.1 S1
M1002 judge_flag g39_3rd_layer_detect_flag
M622 J1
    ; enable nozzle clog detect at 3rd layer
    


    M622.1 S1
    M1002 judge_flag g39_detection_flag
    M622 J1
      
        M622.1 S0
        M1002 judge_flag g39_mass_exceed_flag
        M622 J1
        
            G392 S0
            M400
            G90
            M83
            M204 S5000
            G0 Z8.2 F4000
            G39.3 S1
            G0 Z8.2 F4000
            G392 S0
          
        M623
    
    M623
M623
; SKIPPABLE_END




G1 X80.95 Y85.326 F42000
G1 Z7.8
G1 E.8 F1800
; FEATURE: Sparse infill
; LINE_WIDTH: 0.45
G1 F3673
M204 S6000
G1 X80.95 Y83.698 E.05401
G1 X83.698 Y80.95 E.12889
G1 X80.95 Y80.95 E.09114
G1 X99.05 Y99.05 E.84908
G1 X99.05 Y96.302 E.09114
G1 X96.302 Y99.05 E.12889
G1 X91.374 Y99.05 E.16349
G1 X80.95 Y88.626 E.48898
G1 X80.95 Y91.374 E.09114
G1 X91.374 Y80.95 E.48898
G1 X88.626 Y80.95 E.09114
G1 X99.05 Y91.374 E.48898
G1 X99.05 Y88.626 E.09114
G1 X88.626 Y99.05 E.48898
G1 X83.698 Y99.05 E.16349
G1 X80.95 Y96.302 E.12889
G1 X80.95 Y99.05 E.09114
G1 X99.05 Y80.95 E.84908
G1 X96.302 Y80.95 E.09114
G1 X99.05 Y83.698 E.12889
G1 X99.05 Y85.326 E.05401
; CHANGE_LAYER
; Z_HEIGHT: 8
; LAYER_HEIGHT: 0.2
; WIPE_START
G1 F15476.087
G1 X99.05 Y83.698 E-.61876
G1 X98.787 Y83.435 E-.14124
; WIPE_END
G1 E-.04 F1800
; layer num/total_layer_count: 40/100
; update layer progress
M73 L40
M991 S0 P39 ;notify layer change
; OBJECT_ID: 15
M204 S10000
G17
G3 Z8.2 I-1.216 J.047 P1  F42000
G1 X99.398 Y99.398 Z8.2
G1 Z8
G1 E.8 F1800
; FEATURE: Inner wall
G1 F3683
M204 S6000
G1 X80.602 Y99.398 E.62349
G1 X80.602 Y80.602 E.62349
G1 X99.398 Y80.602 E.62349
G1 X99.398 Y99.338 E.6215
M204 S250
G1 X99.79 Y99.79 F42000
; FEATURE: Outer wall
; LINE_WIDTH: 0.42
G1 F3683
M204 S5000
G1 X80.21 Y99.79 E.60164
G1 X80.21 Y80.21 E.60164
G1 X99.79 Y80.21 E.60164
G1 X99.79 Y99.73 E.5998
; WIPE_START
G1 F12000
M204 S6000
G1 X97.79 Y99.736 E-.76
; WIPE_END
G1 E-.04 F1800
M204 S10000
G17
G3 Z8.4 I1.217 J0 P1  F42000
;===================== date: 20250206 =====================

; don't support timelapse gcode in spiral_mode and by object sequence for I3 structure printer
; SKIPPABLE_START
; SKIPTYPE: timelapse
M622.1 S1 ; for prev firmware, default turned on
M1002 judge_flag timelapse_record_flag
M622 J1
G92 E0
M73 P57 R8
G1 Z8.4
G1 X0 Y90 F18000 ; move to safe pos
G1 X-13.0 F3000 ; move to safe pos
M400
M1004 S5 P1  ; external shutter
M400 P300
M971 S11 C11 O0
G92 E0
G1 X0 F18000
M623

; SKIPTYPE: head_wrap_detect
M622.1 S1
M1002 judge_flag g39_3rd_layer_detect_flag
M622 J1
    ; enable nozzle clog detect at 3rd layer
    


    M622.1 S1
    M1002 judge_flag g39_detection_flag
    M622 J1
      
        M622.1 S0
        M1002 judge_flag g39_mass_exceed_flag
        M622 J1
        
            G392 S0
            M400
            G90
            M83
            M204 S5000
            G0 Z8.4 F4000
            G39.3 S1
            G0 Z8.4 F4000
            G392 S0
          
        M623
    
    M623
M623
; SKIPPABLE_END




G1 X99.05 Y85.326 F42000
G1 Z8
G1 E.8 F1800
; FEATURE: Sparse infill
; LINE_WIDTH: 0.45
G1 F3683
M204 S6000
G1 X99.05 Y83.698 E.05401
G1 X96.302 Y80.95 E.12889
G1 X99.05 Y80.95 E.09114
G1 X80.95 Y99.05 E.84908
G1 X80.95 Y96.302 E.09114
G1 X83.698 Y99.05 E.12889
G1 X88.626 Y99.05 E.16349
G1 X99.05 Y88.626 E.48898
G1 X99.05 Y91.374 E.09114
G1 X88.626 Y80.95 E.48898
G1 X91.374 Y80.95 E.09114
G1 X80.95 Y91.374 E.48898
G1 X80.95 Y88.626 E.09114
G1 X91.374 Y99.05 E.48898
G1 X96.302 Y99.05 E.16349
G1 X99.05 Y96.302 E.12889
G1 X99.05 Y99.05 E.09114
G1 X80.95 Y80.95 E.84908
G1 X83.698 Y80.95 E.09114
G1 X80.95 Y83.698 E.12889
G1 X80.95 Y85.326 E.05401
; CHANGE_LAYER
; Z_HEIGHT: 8.2
; LAYER_HEIGHT: 0.2
; WIPE_START
G1 F15476.087
G1 X80.95 Y83.698 E-.61876
G1 X81.213 Y83.435 E-.14124
; WIPE_END
G1 E-.04 F1800
; layer num/total_layer_count: 41/100
; update layer progress
M73 L41
M991 S0 P40 ;notify layer change
; OBJECT_ID: 15
M204 S10000
G17
G3 Z8.4 I-.803 J.915 P1  F42000
G1 X99.398 Y99.398 Z8.4
G1 Z8.2
G1 E.8 F1800
; FEATURE: Inner wall
G1 F3673
M204 S6000
G1 X80.602 Y99.398 E.62349
G1 X80.602 Y80.602 E.62349
G1 X99.398 Y80.602 E.62349
G1 X99.398 Y99.338 E.6215
M204 S250
G1 X99.79 Y99.79 F42000
; FEATURE: Outer wall
; LINE_WIDTH: 0.42
G1 F3673
M204 S5000
G1 X80.21 Y99.79 E.60164
G1 X80.21 Y80.21 E.60164
M73 P57 R7
G1 X99.79 Y80.21 E.60164
G1 X99.79 Y99.73 E.5998
; WIPE_START
G1 F12000
M204 S6000
G1 X97.79 Y99.736 E-.76
; WIPE_END
G1 E-.04 F1800
M204 S10000
G17
G3 Z8.6 I1.217 J0 P1  F42000
;===================== date: 20250206 =====================

; don't support timelapse gcode in spiral_mode and by object sequence for I3 structure printer
; SKIPPABLE_START
; SKIPTYPE: timelapse
M622.1 S1 ; for prev firmware, default turned on
M1002 judge_flag timelapse_record_flag
M622 J1
G92 E0
G1 Z8.6
G1 X0 Y90 F18000 ; move to safe pos
G1 X-13.0 F3000 ; move to safe pos
M400
M1004 S5 P1  ; external shutter
M400 P300
M971 S11 C11 O0
G92 E0
G1 X0 F18000
M623

; SKIPTYPE: head_wrap_detect
M622.1 S1
M1002 judge_flag g39_3rd_layer_detect_flag
M622 J1
    ; enable nozzle clog detect at 3rd layer
    


    M622.1 S1
    M1002 judge_flag g39_detection_flag
    M622 J1
      
        M622.1 S0
        M1002 judge_flag g39_mass_exceed_flag
        M622 J1
        
            G392 S0
            M400
            G90
            M83
            M204 S5000
            G0 Z8.6 F4000
            G39.3 S1
            G0 Z8.6 F4000
            G392 S0
          
        M623
    
    M623
M623
; SKIPPABLE_END




G1 X80.95 Y85.326 F42000
G1 Z8.2
G1 E.8 F1800
; FEATURE: Sparse infill
; LINE_WIDTH: 0.45
G1 F3673
M204 S6000
G1 X80.95 Y83.698 E.05401
G1 X83.698 Y80.95 E.12889
G1 X80.95 Y80.95 E.09114
G1 X99.05 Y99.05 E.84908
G1 X99.05 Y96.302 E.09114
G1 X96.302 Y99.05 E.12889
G1 X91.374 Y99.05 E.16349
G1 X80.95 Y88.626 E.48898
G1 X80.95 Y91.374 E.09114
G1 X91.374 Y80.95 E.48898
G1 X88.626 Y80.95 E.09114
G1 X99.05 Y91.374 E.48898
G1 X99.05 Y88.626 E.09114
G1 X88.626 Y99.05 E.48898
G1 X83.698 Y99.05 E.16349
G1 X80.95 Y96.302 E.12889
G1 X80.95 Y99.05 E.09114
G1 X99.05 Y80.95 E.84908
G1 X96.302 Y80.95 E.09114
G1 X99.05 Y83.698 E.12889
G1 X99.05 Y85.326 E.05401
; CHANGE_LAYER
; Z_HEIGHT: 8.4
; LAYER_HEIGHT: 0.2
; WIPE_START
G1 F15476.087
G1 X99.05 Y83.698 E-.61876
G1 X98.787 Y83.435 E-.14124
; WIPE_END
G1 E-.04 F1800
; layer num/total_layer_count: 42/100
; update layer progress
M73 L42
M991 S0 P41 ;notify layer change
; OBJECT_ID: 15
M204 S10000
G17
G3 Z8.6 I-1.216 J.047 P1  F42000
G1 X99.398 Y99.398 Z8.6
G1 Z8.4
G1 E.8 F1800
; FEATURE: Inner wall
G1 F3683
M204 S6000
G1 X80.602 Y99.398 E.62349
G1 X80.602 Y80.602 E.62349
G1 X99.398 Y80.602 E.62349
M73 P58 R7
G1 X99.398 Y99.338 E.6215
M204 S250
G1 X99.79 Y99.79 F42000
; FEATURE: Outer wall
; LINE_WIDTH: 0.42
G1 F3683
M204 S5000
G1 X80.21 Y99.79 E.60164
G1 X80.21 Y80.21 E.60164
G1 X99.79 Y80.21 E.60164
G1 X99.79 Y99.73 E.5998
; WIPE_START
G1 F12000
M204 S6000
G1 X97.79 Y99.736 E-.76
; WIPE_END
G1 E-.04 F1800
M204 S10000
G17
G3 Z8.8 I1.217 J0 P1  F42000
;===================== date: 20250206 =====================

; don't support timelapse gcode in spiral_mode and by object sequence for I3 structure printer
; SKIPPABLE_START
; SKIPTYPE: timelapse
M622.1 S1 ; for prev firmware, default turned on
M1002 judge_flag timelapse_record_flag
M622 J1
G92 E0
G1 Z8.8
G1 X0 Y90 F18000 ; move to safe pos
G1 X-13.0 F3000 ; move to safe pos
M400
M1004 S5 P1  ; external shutter
M400 P300
M971 S11 C11 O0
G92 E0
G1 X0 F18000
M623

; SKIPTYPE: head_wrap_detect
M622.1 S1
M1002 judge_flag g39_3rd_layer_detect_flag
M622 J1
    ; enable nozzle clog detect at 3rd layer
    


    M622.1 S1
    M1002 judge_flag g39_detection_flag
    M622 J1
      
        M622.1 S0
        M1002 judge_flag g39_mass_exceed_flag
        M622 J1
        
            G392 S0
            M400
            G90
            M83
            M204 S5000
            G0 Z8.8 F4000
            G39.3 S1
            G0 Z8.8 F4000
            G392 S0
          
        M623
    
    M623
M623
; SKIPPABLE_END




G1 X99.05 Y85.326 F42000
G1 Z8.4
G1 E.8 F1800
; FEATURE: Sparse infill
; LINE_WIDTH: 0.45
G1 F3683
M204 S6000
G1 X99.05 Y83.698 E.05401
G1 X96.302 Y80.95 E.12889
G1 X99.05 Y80.95 E.09114
G1 X80.95 Y99.05 E.84908
G1 X80.95 Y96.302 E.09114
G1 X83.698 Y99.05 E.12889
G1 X88.626 Y99.05 E.16349
G1 X99.05 Y88.626 E.48898
G1 X99.05 Y91.374 E.09114
G1 X88.626 Y80.95 E.48898
G1 X91.374 Y80.95 E.09114
G1 X80.95 Y91.374 E.48898
G1 X80.95 Y88.626 E.09114
G1 X91.374 Y99.05 E.48898
G1 X96.302 Y99.05 E.16349
G1 X99.05 Y96.302 E.12889
G1 X99.05 Y99.05 E.09114
G1 X80.95 Y80.95 E.84908
G1 X83.698 Y80.95 E.09114
G1 X80.95 Y83.698 E.12889
G1 X80.95 Y85.326 E.05401
; CHANGE_LAYER
; Z_HEIGHT: 8.6
; LAYER_HEIGHT: 0.200001
; WIPE_START
G1 F15476.087
G1 X80.95 Y83.698 E-.61876
G1 X81.213 Y83.435 E-.14124
; WIPE_END
G1 E-.04 F1800
; layer num/total_layer_count: 43/100
; update layer progress
M73 L43
M991 S0 P42 ;notify layer change
; OBJECT_ID: 15
M204 S10000
G17
G3 Z8.8 I-.803 J.915 P1  F42000
G1 X99.398 Y99.398 Z8.8
G1 Z8.6
G1 E.8 F1800
; FEATURE: Inner wall
G1 F3673
M204 S6000
G1 X80.602 Y99.398 E.62349
G1 X80.602 Y80.602 E.62349
G1 X99.398 Y80.602 E.62349
G1 X99.398 Y99.338 E.6215
M204 S250
G1 X99.79 Y99.79 F42000
; FEATURE: Outer wall
; LINE_WIDTH: 0.42
G1 F3673
M204 S5000
G1 X80.21 Y99.79 E.60164
G1 X80.21 Y80.21 E.60164
G1 X99.79 Y80.21 E.60164
G1 X99.79 Y99.73 E.5998
; WIPE_START
G1 F12000
M204 S6000
G1 X97.79 Y99.736 E-.76
; WIPE_END
G1 E-.04 F1800
M204 S10000
G17
G3 Z9 I1.217 J0 P1  F42000
;===================== date: 20250206 =====================

; don't support timelapse gcode in spiral_mode and by object sequence for I3 structure printer
; SKIPPABLE_START
; SKIPTYPE: timelapse
M622.1 S1 ; for prev firmware, default turned on
M1002 judge_flag timelapse_record_flag
M622 J1
G92 E0
G1 Z9
G1 X0 Y90 F18000 ; move to safe pos
G1 X-13.0 F3000 ; move to safe pos
M400
M1004 S5 P1  ; external shutter
M400 P300
M971 S11 C11 O0
G92 E0
G1 X0 F18000
M623

; SKIPTYPE: head_wrap_detect
M622.1 S1
M1002 judge_flag g39_3rd_layer_detect_flag
M622 J1
    ; enable nozzle clog detect at 3rd layer
    


    M622.1 S1
    M1002 judge_flag g39_detection_flag
    M622 J1
      
        M622.1 S0
        M1002 judge_flag g39_mass_exceed_flag
        M622 J1
        
            G392 S0
            M400
            G90
            M83
            M204 S5000
            G0 Z9 F4000
            G39.3 S1
            G0 Z9 F4000
            G392 S0
          
        M623
    
    M623
M623
; SKIPPABLE_END




G1 X80.95 Y85.326 F42000
G1 Z8.6
G1 E.8 F1800
; FEATURE: Sparse infill
; LINE_WIDTH: 0.45
G1 F3673
M204 S6000
G1 X80.95 Y83.698 E.05401
G1 X83.698 Y80.95 E.12889
G1 X80.95 Y80.95 E.09114
G1 X99.05 Y99.05 E.84908
G1 X99.05 Y96.302 E.09114
G1 X96.302 Y99.05 E.12889
G1 X91.374 Y99.05 E.16349
G1 X80.95 Y88.626 E.48898
G1 X80.95 Y91.374 E.09114
G1 X91.374 Y80.95 E.48898
M73 P59 R7
G1 X88.626 Y80.95 E.09114
G1 X99.05 Y91.374 E.48898
G1 X99.05 Y88.626 E.09114
G1 X88.626 Y99.05 E.48898
G1 X83.698 Y99.05 E.16349
G1 X80.95 Y96.302 E.12889
G1 X80.95 Y99.05 E.09114
G1 X99.05 Y80.95 E.84908
G1 X96.302 Y80.95 E.09114
G1 X99.05 Y83.698 E.12889
G1 X99.05 Y85.326 E.05401
; CHANGE_LAYER
; Z_HEIGHT: 8.8
; LAYER_HEIGHT: 0.2
; WIPE_START
G1 F15476.087
G1 X99.05 Y83.698 E-.61876
G1 X98.787 Y83.435 E-.14124
; WIPE_END
G1 E-.04 F1800
; layer num/total_layer_count: 44/100
; update layer progress
M73 L44
M991 S0 P43 ;notify layer change
; OBJECT_ID: 15
M204 S10000
G17
G3 Z9 I-1.216 J.047 P1  F42000
G1 X99.398 Y99.398 Z9
G1 Z8.8
G1 E.8 F1800
; FEATURE: Inner wall
G1 F3683
M204 S6000
G1 X80.602 Y99.398 E.62349
G1 X80.602 Y80.602 E.62349
G1 X99.398 Y80.602 E.62349
G1 X99.398 Y99.338 E.6215
M204 S250
G1 X99.79 Y99.79 F42000
; FEATURE: Outer wall
; LINE_WIDTH: 0.42
G1 F3683
M204 S5000
G1 X80.21 Y99.79 E.60164
G1 X80.21 Y80.21 E.60164
G1 X99.79 Y80.21 E.60164
G1 X99.79 Y99.73 E.5998
; WIPE_START
G1 F12000
M204 S6000
G1 X97.79 Y99.736 E-.76
; WIPE_END
G1 E-.04 F1800
M204 S10000
G17
G3 Z9.2 I1.217 J0 P1  F42000
;===================== date: 20250206 =====================

; don't support timelapse gcode in spiral_mode and by object sequence for I3 structure printer
; SKIPPABLE_START
; SKIPTYPE: timelapse
M622.1 S1 ; for prev firmware, default turned on
M1002 judge_flag timelapse_record_flag
M622 J1
G92 E0
G1 Z9.2
G1 X0 Y90 F18000 ; move to safe pos
G1 X-13.0 F3000 ; move to safe pos
M400
M1004 S5 P1  ; external shutter
M400 P300
M971 S11 C11 O0
G92 E0
G1 X0 F18000
M623

; SKIPTYPE: head_wrap_detect
M622.1 S1
M1002 judge_flag g39_3rd_layer_detect_flag
M622 J1
    ; enable nozzle clog detect at 3rd layer
    


    M622.1 S1
    M1002 judge_flag g39_detection_flag
    M622 J1
      
        M622.1 S0
        M1002 judge_flag g39_mass_exceed_flag
        M622 J1
        
            G392 S0
            M400
            G90
            M83
            M204 S5000
            G0 Z9.2 F4000
            G39.3 S1
            G0 Z9.2 F4000
            G392 S0
          
        M623
    
    M623
M623
; SKIPPABLE_END




G1 X99.05 Y85.326 F42000
G1 Z8.8
G1 E.8 F1800
; FEATURE: Sparse infill
; LINE_WIDTH: 0.45
G1 F3683
M204 S6000
G1 X99.05 Y83.698 E.05401
G1 X96.302 Y80.95 E.12889
G1 X99.05 Y80.95 E.09114
G1 X80.95 Y99.05 E.84908
G1 X80.95 Y96.302 E.09114
G1 X83.698 Y99.05 E.12889
G1 X88.626 Y99.05 E.16349
G1 X99.05 Y88.626 E.48898
G1 X99.05 Y91.374 E.09114
G1 X88.626 Y80.95 E.48898
G1 X91.374 Y80.95 E.09114
G1 X80.95 Y91.374 E.48898
G1 X80.95 Y88.626 E.09114
G1 X91.374 Y99.05 E.48898
G1 X96.302 Y99.05 E.16349
G1 X99.05 Y96.302 E.12889
G1 X99.05 Y99.05 E.09114
G1 X80.95 Y80.95 E.84908
G1 X83.698 Y80.95 E.09114
G1 X80.95 Y83.698 E.12889
G1 X80.95 Y85.326 E.05401
; CHANGE_LAYER
; Z_HEIGHT: 9
; LAYER_HEIGHT: 0.2
; WIPE_START
G1 F15476.087
G1 X80.95 Y83.698 E-.61876
G1 X81.213 Y83.435 E-.14124
; WIPE_END
G1 E-.04 F1800
; layer num/total_layer_count: 45/100
; update layer progress
M73 L45
M991 S0 P44 ;notify layer change
; OBJECT_ID: 15
M204 S10000
G17
G3 Z9.2 I-.803 J.915 P1  F42000
G1 X99.398 Y99.398 Z9.2
G1 Z9
G1 E.8 F1800
; FEATURE: Inner wall
G1 F3673
M204 S6000
G1 X80.602 Y99.398 E.62349
G1 X80.602 Y80.602 E.62349
G1 X99.398 Y80.602 E.62349
G1 X99.398 Y99.338 E.6215
M204 S250
G1 X99.79 Y99.79 F42000
; FEATURE: Outer wall
; LINE_WIDTH: 0.42
G1 F3673
M204 S5000
G1 X80.21 Y99.79 E.60164
G1 X80.21 Y80.21 E.60164
G1 X99.79 Y80.21 E.60164
G1 X99.79 Y99.73 E.5998
; WIPE_START
G1 F12000
M204 S6000
G1 X97.79 Y99.736 E-.76
; WIPE_END
G1 E-.04 F1800
M204 S10000
G17
G3 Z9.4 I1.217 J0 P1  F42000
;===================== date: 20250206 =====================

; don't support timelapse gcode in spiral_mode and by object sequence for I3 structure printer
; SKIPPABLE_START
; SKIPTYPE: timelapse
M622.1 S1 ; for prev firmware, default turned on
M1002 judge_flag timelapse_record_flag
M622 J1
G92 E0
G1 Z9.4
G1 X0 Y90 F18000 ; move to safe pos
M73 P60 R7
G1 X-13.0 F3000 ; move to safe pos
M400
M1004 S5 P1  ; external shutter
M400 P300
M971 S11 C11 O0
G92 E0
G1 X0 F18000
M623

; SKIPTYPE: head_wrap_detect
M622.1 S1
M1002 judge_flag g39_3rd_layer_detect_flag
M622 J1
    ; enable nozzle clog detect at 3rd layer
    


    M622.1 S1
    M1002 judge_flag g39_detection_flag
    M622 J1
      
        M622.1 S0
        M1002 judge_flag g39_mass_exceed_flag
        M622 J1
        
            G392 S0
            M400
            G90
            M83
            M204 S5000
            G0 Z9.4 F4000
            G39.3 S1
            G0 Z9.4 F4000
            G392 S0
          
        M623
    
    M623
M623
; SKIPPABLE_END




G1 X80.95 Y85.326 F42000
G1 Z9
G1 E.8 F1800
; FEATURE: Sparse infill
; LINE_WIDTH: 0.45
G1 F3673
M204 S6000
G1 X80.95 Y83.698 E.05401
G1 X83.698 Y80.95 E.12889
G1 X80.95 Y80.95 E.09114
G1 X99.05 Y99.05 E.84908
G1 X99.05 Y96.302 E.09114
G1 X96.302 Y99.05 E.12889
G1 X91.374 Y99.05 E.16349
G1 X80.95 Y88.626 E.48898
G1 X80.95 Y91.374 E.09114
G1 X91.374 Y80.95 E.48898
G1 X88.626 Y80.95 E.09114
G1 X99.05 Y91.374 E.48898
G1 X99.05 Y88.626 E.09114
G1 X88.626 Y99.05 E.48898
G1 X83.698 Y99.05 E.16349
G1 X80.95 Y96.302 E.12889
G1 X80.95 Y99.05 E.09114
G1 X99.05 Y80.95 E.84908
G1 X96.302 Y80.95 E.09114
G1 X99.05 Y83.698 E.12889
G1 X99.05 Y85.326 E.05401
; CHANGE_LAYER
; Z_HEIGHT: 9.2
; LAYER_HEIGHT: 0.2
; WIPE_START
G1 F15476.087
G1 X99.05 Y83.698 E-.61876
G1 X98.787 Y83.435 E-.14124
; WIPE_END
G1 E-.04 F1800
; layer num/total_layer_count: 46/100
; update layer progress
M73 L46
M991 S0 P45 ;notify layer change
; OBJECT_ID: 15
M204 S10000
G17
G3 Z9.4 I-1.216 J.047 P1  F42000
G1 X99.398 Y99.398 Z9.4
G1 Z9.2
G1 E.8 F1800
; FEATURE: Inner wall
G1 F3683
M204 S6000
G1 X80.602 Y99.398 E.62349
G1 X80.602 Y80.602 E.62349
G1 X99.398 Y80.602 E.62349
G1 X99.398 Y99.338 E.6215
M204 S250
G1 X99.79 Y99.79 F42000
; FEATURE: Outer wall
; LINE_WIDTH: 0.42
G1 F3683
M204 S5000
G1 X80.21 Y99.79 E.60164
G1 X80.21 Y80.21 E.60164
G1 X99.79 Y80.21 E.60164
G1 X99.79 Y99.73 E.5998
; WIPE_START
G1 F12000
M204 S6000
G1 X97.79 Y99.736 E-.76
; WIPE_END
G1 E-.04 F1800
M204 S10000
G17
G3 Z9.6 I1.217 J0 P1  F42000
;===================== date: 20250206 =====================

; don't support timelapse gcode in spiral_mode and by object sequence for I3 structure printer
; SKIPPABLE_START
; SKIPTYPE: timelapse
M622.1 S1 ; for prev firmware, default turned on
M1002 judge_flag timelapse_record_flag
M622 J1
G92 E0
G1 Z9.6
G1 X0 Y90 F18000 ; move to safe pos
G1 X-13.0 F3000 ; move to safe pos
M400
M1004 S5 P1  ; external shutter
M400 P300
M971 S11 C11 O0
G92 E0
G1 X0 F18000
M623

; SKIPTYPE: head_wrap_detect
M622.1 S1
M1002 judge_flag g39_3rd_layer_detect_flag
M622 J1
    ; enable nozzle clog detect at 3rd layer
    


    M622.1 S1
    M1002 judge_flag g39_detection_flag
    M622 J1
      
        M622.1 S0
        M1002 judge_flag g39_mass_exceed_flag
        M622 J1
        
            G392 S0
            M400
            G90
            M83
            M204 S5000
            G0 Z9.6 F4000
            G39.3 S1
            G0 Z9.6 F4000
            G392 S0
          
        M623
    
    M623
M623
; SKIPPABLE_END




G1 X99.05 Y85.326 F42000
G1 Z9.2
G1 E.8 F1800
; FEATURE: Sparse infill
; LINE_WIDTH: 0.45
G1 F3683
M204 S6000
G1 X99.05 Y83.698 E.05401
G1 X96.302 Y80.95 E.12889
G1 X99.05 Y80.95 E.09114
G1 X80.95 Y99.05 E.84908
G1 X80.95 Y96.302 E.09114
G1 X83.698 Y99.05 E.12889
G1 X88.626 Y99.05 E.16349
G1 X99.05 Y88.626 E.48898
G1 X99.05 Y91.374 E.09114
G1 X88.626 Y80.95 E.48898
G1 X91.374 Y80.95 E.09114
G1 X80.95 Y91.374 E.48898
G1 X80.95 Y88.626 E.09114
G1 X91.374 Y99.05 E.48898
G1 X96.302 Y99.05 E.16349
G1 X99.05 Y96.302 E.12889
G1 X99.05 Y99.05 E.09114
G1 X80.95 Y80.95 E.84908
G1 X83.698 Y80.95 E.09114
G1 X80.95 Y83.698 E.12889
G1 X80.95 Y85.326 E.05401
; CHANGE_LAYER
; Z_HEIGHT: 9.4
; LAYER_HEIGHT: 0.2
; WIPE_START
G1 F15476.087
G1 X80.95 Y83.698 E-.61876
G1 X81.213 Y83.435 E-.14124
; WIPE_END
G1 E-.04 F1800
; layer num/total_layer_count: 47/100
; update layer progress
M73 L47
M991 S0 P46 ;notify layer change
; OBJECT_ID: 15
M204 S10000
G17
G3 Z9.6 I-.803 J.915 P1  F42000
M73 P61 R7
G1 X99.398 Y99.398 Z9.6
G1 Z9.4
G1 E.8 F1800
; FEATURE: Inner wall
G1 F3673
M204 S6000
G1 X80.602 Y99.398 E.62349
G1 X80.602 Y80.602 E.62349
G1 X99.398 Y80.602 E.62349
G1 X99.398 Y99.338 E.6215
M204 S250
G1 X99.79 Y99.79 F42000
; FEATURE: Outer wall
; LINE_WIDTH: 0.42
G1 F3673
M204 S5000
G1 X80.21 Y99.79 E.60164
G1 X80.21 Y80.21 E.60164
G1 X99.79 Y80.21 E.60164
G1 X99.79 Y99.73 E.5998
; WIPE_START
G1 F12000
M204 S6000
G1 X97.79 Y99.736 E-.76
; WIPE_END
G1 E-.04 F1800
M204 S10000
G17
G3 Z9.8 I1.217 J0 P1  F42000
;===================== date: 20250206 =====================

; don't support timelapse gcode in spiral_mode and by object sequence for I3 structure printer
; SKIPPABLE_START
; SKIPTYPE: timelapse
M622.1 S1 ; for prev firmware, default turned on
M1002 judge_flag timelapse_record_flag
M622 J1
G92 E0
G1 Z9.8
G1 X0 Y90 F18000 ; move to safe pos
G1 X-13.0 F3000 ; move to safe pos
M400
M1004 S5 P1  ; external shutter
M400 P300
M971 S11 C11 O0
G92 E0
G1 X0 F18000
M623

; SKIPTYPE: head_wrap_detect
M622.1 S1
M1002 judge_flag g39_3rd_layer_detect_flag
M622 J1
    ; enable nozzle clog detect at 3rd layer
    


    M622.1 S1
    M1002 judge_flag g39_detection_flag
    M622 J1
      
        M622.1 S0
        M1002 judge_flag g39_mass_exceed_flag
        M622 J1
        
            G392 S0
            M400
            G90
            M83
            M204 S5000
            G0 Z9.8 F4000
            G39.3 S1
            G0 Z9.8 F4000
            G392 S0
          
        M623
    
    M623
M623
; SKIPPABLE_END




G1 X80.95 Y85.326 F42000
G1 Z9.4
G1 E.8 F1800
; FEATURE: Sparse infill
; LINE_WIDTH: 0.45
G1 F3673
M204 S6000
G1 X80.95 Y83.698 E.05401
G1 X83.698 Y80.95 E.12889
G1 X80.95 Y80.95 E.09114
G1 X99.05 Y99.05 E.84908
G1 X99.05 Y96.302 E.09114
G1 X96.302 Y99.05 E.12889
G1 X91.374 Y99.05 E.16349
G1 X80.95 Y88.626 E.48898
G1 X80.95 Y91.374 E.09114
G1 X91.374 Y80.95 E.48898
G1 X88.626 Y80.95 E.09114
G1 X99.05 Y91.374 E.48898
G1 X99.05 Y88.626 E.09114
G1 X88.626 Y99.05 E.48898
G1 X83.698 Y99.05 E.16349
G1 X80.95 Y96.302 E.12889
G1 X80.95 Y99.05 E.09114
G1 X99.05 Y80.95 E.84908
G1 X96.302 Y80.95 E.09114
G1 X99.05 Y83.698 E.12889
G1 X99.05 Y85.326 E.05401
; CHANGE_LAYER
; Z_HEIGHT: 9.6
; LAYER_HEIGHT: 0.200001
; WIPE_START
G1 F15476.087
G1 X99.05 Y83.698 E-.61876
G1 X98.787 Y83.435 E-.14124
; WIPE_END
G1 E-.04 F1800
; layer num/total_layer_count: 48/100
; update layer progress
M73 L48
M991 S0 P47 ;notify layer change
; OBJECT_ID: 15
M204 S10000
G17
G3 Z9.8 I-1.216 J.047 P1  F42000
G1 X99.398 Y99.398 Z9.8
G1 Z9.6
G1 E.8 F1800
; FEATURE: Inner wall
G1 F3683
M204 S6000
G1 X80.602 Y99.398 E.62349
G1 X80.602 Y80.602 E.62349
G1 X99.398 Y80.602 E.62349
G1 X99.398 Y99.338 E.6215
M204 S250
G1 X99.79 Y99.79 F42000
; FEATURE: Outer wall
; LINE_WIDTH: 0.42
G1 F3683
M204 S5000
G1 X80.21 Y99.79 E.60164
G1 X80.21 Y80.21 E.60164
G1 X99.79 Y80.21 E.60164
G1 X99.79 Y99.73 E.5998
; WIPE_START
G1 F12000
M204 S6000
G1 X97.79 Y99.736 E-.76
; WIPE_END
G1 E-.04 F1800
M204 S10000
G17
G3 Z10 I1.217 J0 P1  F42000
;===================== date: 20250206 =====================

; don't support timelapse gcode in spiral_mode and by object sequence for I3 structure printer
; SKIPPABLE_START
; SKIPTYPE: timelapse
M622.1 S1 ; for prev firmware, default turned on
M1002 judge_flag timelapse_record_flag
M622 J1
G92 E0
G1 Z10
G1 X0 Y90 F18000 ; move to safe pos
G1 X-13.0 F3000 ; move to safe pos
M400
M1004 S5 P1  ; external shutter
M400 P300
M971 S11 C11 O0
G92 E0
G1 X0 F18000
M623

; SKIPTYPE: head_wrap_detect
M622.1 S1
M1002 judge_flag g39_3rd_layer_detect_flag
M622 J1
    ; enable nozzle clog detect at 3rd layer
    


    M622.1 S1
    M1002 judge_flag g39_detection_flag
    M622 J1
      
        M622.1 S0
        M1002 judge_flag g39_mass_exceed_flag
        M622 J1
        
            G392 S0
            M400
            G90
            M83
            M204 S5000
            G0 Z10 F4000
            G39.3 S1
            G0 Z10 F4000
            G392 S0
          
        M623
    
    M623
M623
; SKIPPABLE_END




G1 X99.05 Y85.326 F42000
G1 Z9.6
G1 E.8 F1800
; FEATURE: Sparse infill
; LINE_WIDTH: 0.45
G1 F3683
M204 S6000
G1 X99.05 Y83.698 E.05401
G1 X96.302 Y80.95 E.12889
G1 X99.05 Y80.95 E.09114
G1 X80.95 Y99.05 E.84908
G1 X80.95 Y96.302 E.09114
G1 X83.698 Y99.05 E.12889
G1 X88.626 Y99.05 E.16349
G1 X99.05 Y88.626 E.48898
G1 X99.05 Y91.374 E.09114
M73 P62 R7
G1 X88.626 Y80.95 E.48898
G1 X91.374 Y80.95 E.09114
G1 X80.95 Y91.374 E.48898
G1 X80.95 Y88.626 E.09114
G1 X91.374 Y99.05 E.48898
G1 X96.302 Y99.05 E.16349
G1 X99.05 Y96.302 E.12889
G1 X99.05 Y99.05 E.09114
G1 X80.95 Y80.95 E.84908
G1 X83.698 Y80.95 E.09114
G1 X80.95 Y83.698 E.12889
G1 X80.95 Y85.326 E.05401
; CHANGE_LAYER
; Z_HEIGHT: 9.8
; LAYER_HEIGHT: 0.2
; WIPE_START
G1 F15476.087
G1 X80.95 Y83.698 E-.61876
G1 X81.213 Y83.435 E-.14124
; WIPE_END
G1 E-.04 F1800
; layer num/total_layer_count: 49/100
; update layer progress
M73 L49
M991 S0 P48 ;notify layer change
; OBJECT_ID: 15
M204 S10000
G17
G3 Z10 I-.803 J.915 P1  F42000
G1 X99.398 Y99.398 Z10
G1 Z9.8
G1 E.8 F1800
; FEATURE: Inner wall
G1 F3673
M204 S6000
G1 X80.602 Y99.398 E.62349
G1 X80.602 Y80.602 E.62349
G1 X99.398 Y80.602 E.62349
G1 X99.398 Y99.338 E.6215
M204 S250
G1 X99.79 Y99.79 F42000
; FEATURE: Outer wall
; LINE_WIDTH: 0.42
G1 F3673
M204 S5000
G1 X80.21 Y99.79 E.60164
G1 X80.21 Y80.21 E.60164
G1 X99.79 Y80.21 E.60164
G1 X99.79 Y99.73 E.5998
; WIPE_START
G1 F12000
M204 S6000
G1 X97.79 Y99.736 E-.76
; WIPE_END
G1 E-.04 F1800
M204 S10000
G17
G3 Z10.2 I1.217 J0 P1  F42000
;===================== date: 20250206 =====================

; don't support timelapse gcode in spiral_mode and by object sequence for I3 structure printer
; SKIPPABLE_START
; SKIPTYPE: timelapse
M622.1 S1 ; for prev firmware, default turned on
M1002 judge_flag timelapse_record_flag
M622 J1
G92 E0
G1 Z10.2
G1 X0 Y90 F18000 ; move to safe pos
G1 X-13.0 F3000 ; move to safe pos
M400
M1004 S5 P1  ; external shutter
M400 P300
M971 S11 C11 O0
G92 E0
G1 X0 F18000
M623

; SKIPTYPE: head_wrap_detect
M622.1 S1
M1002 judge_flag g39_3rd_layer_detect_flag
M622 J1
    ; enable nozzle clog detect at 3rd layer
    


    M622.1 S1
    M1002 judge_flag g39_detection_flag
    M622 J1
      
        M622.1 S0
        M1002 judge_flag g39_mass_exceed_flag
        M622 J1
        
            G392 S0
            M400
            G90
            M83
            M204 S5000
            G0 Z10.2 F4000
            G39.3 S1
            G0 Z10.2 F4000
            G392 S0
          
        M623
    
    M623
M623
; SKIPPABLE_END




G1 X80.95 Y85.326 F42000
G1 Z9.8
G1 E.8 F1800
; FEATURE: Sparse infill
; LINE_WIDTH: 0.45
G1 F3673
M204 S6000
G1 X80.95 Y83.698 E.05401
G1 X83.698 Y80.95 E.12889
G1 X80.95 Y80.95 E.09114
G1 X99.05 Y99.05 E.84908
G1 X99.05 Y96.302 E.09114
G1 X96.302 Y99.05 E.12889
G1 X91.374 Y99.05 E.16349
G1 X80.95 Y88.626 E.48898
G1 X80.95 Y91.374 E.09114
G1 X91.374 Y80.95 E.48898
G1 X88.626 Y80.95 E.09114
G1 X99.05 Y91.374 E.48898
G1 X99.05 Y88.626 E.09114
G1 X88.626 Y99.05 E.48898
G1 X83.698 Y99.05 E.16349
G1 X80.95 Y96.302 E.12889
G1 X80.95 Y99.05 E.09114
G1 X99.05 Y80.95 E.84908
G1 X96.302 Y80.95 E.09114
G1 X99.05 Y83.698 E.12889
G1 X99.05 Y85.326 E.05401
; CHANGE_LAYER
; Z_HEIGHT: 10
; LAYER_HEIGHT: 0.2
; WIPE_START
G1 F15476.087
G1 X99.05 Y83.698 E-.61876
G1 X98.787 Y83.435 E-.14124
; WIPE_END
G1 E-.04 F1800
; layer num/total_layer_count: 50/100
; update layer progress
M73 L50
M991 S0 P49 ;notify layer change
; OBJECT_ID: 15
M204 S10000
G17
G3 Z10.2 I-1.216 J.047 P1  F42000
G1 X99.398 Y99.398 Z10.2
G1 Z10
G1 E.8 F1800
; FEATURE: Inner wall
G1 F3683
M204 S6000
M73 P62 R6
G1 X80.602 Y99.398 E.62349
G1 X80.602 Y80.602 E.62349
G1 X99.398 Y80.602 E.62349
G1 X99.398 Y99.338 E.6215
M204 S250
G1 X99.79 Y99.79 F42000
; FEATURE: Outer wall
; LINE_WIDTH: 0.42
G1 F3683
M204 S5000
G1 X80.21 Y99.79 E.60164
G1 X80.21 Y80.21 E.60164
G1 X99.79 Y80.21 E.60164
G1 X99.79 Y99.73 E.5998
; WIPE_START
G1 F12000
M204 S6000
G1 X97.79 Y99.736 E-.76
; WIPE_END
G1 E-.04 F1800
M204 S10000
G17
G3 Z10.4 I1.217 J0 P1  F42000
;===================== date: 20250206 =====================

; don't support timelapse gcode in spiral_mode and by object sequence for I3 structure printer
; SKIPPABLE_START
; SKIPTYPE: timelapse
M622.1 S1 ; for prev firmware, default turned on
M1002 judge_flag timelapse_record_flag
M622 J1
G92 E0
G1 Z10.4
G1 X0 Y90 F18000 ; move to safe pos
G1 X-13.0 F3000 ; move to safe pos
M400
M1004 S5 P1  ; external shutter
M400 P300
M971 S11 C11 O0
G92 E0
G1 X0 F18000
M623

; SKIPTYPE: head_wrap_detect
M622.1 S1
M1002 judge_flag g39_3rd_layer_detect_flag
M622 J1
    ; enable nozzle clog detect at 3rd layer
    


    M622.1 S1
    M1002 judge_flag g39_detection_flag
    M622 J1
      
        M622.1 S0
        M1002 judge_flag g39_mass_exceed_flag
        M622 J1
        
            G392 S0
            M400
            G90
            M83
            M204 S5000
            G0 Z10.4 F4000
            G39.3 S1
            G0 Z10.4 F4000
            G392 S0
          
        M623
    
    M623
M623
; SKIPPABLE_END




G1 X99.05 Y85.326 F42000
G1 Z10
M73 P63 R6
G1 E.8 F1800
; FEATURE: Sparse infill
; LINE_WIDTH: 0.45
G1 F3683
M204 S6000
G1 X99.05 Y83.698 E.05401
G1 X96.302 Y80.95 E.12889
G1 X99.05 Y80.95 E.09114
G1 X80.95 Y99.05 E.84908
G1 X80.95 Y96.302 E.09114
G1 X83.698 Y99.05 E.12889
G1 X88.626 Y99.05 E.16349
G1 X99.05 Y88.626 E.48898
G1 X99.05 Y91.374 E.09114
G1 X88.626 Y80.95 E.48898
G1 X91.374 Y80.95 E.09114
G1 X80.95 Y91.374 E.48898
G1 X80.95 Y88.626 E.09114
G1 X91.374 Y99.05 E.48898
G1 X96.302 Y99.05 E.16349
G1 X99.05 Y96.302 E.12889
G1 X99.05 Y99.05 E.09114
G1 X80.95 Y80.95 E.84908
G1 X83.698 Y80.95 E.09114
G1 X80.95 Y83.698 E.12889
G1 X80.95 Y85.326 E.05401
; CHANGE_LAYER
; Z_HEIGHT: 10.2
; LAYER_HEIGHT: 0.2
; WIPE_START
G1 F15476.087
G1 X80.95 Y83.698 E-.61876
G1 X81.213 Y83.435 E-.14124
; WIPE_END
G1 E-.04 F1800
; layer num/total_layer_count: 51/100
; update layer progress
M73 L51
M991 S0 P50 ;notify layer change
; OBJECT_ID: 15
M204 S10000
G17
G3 Z10.4 I-.803 J.915 P1  F42000
G1 X99.398 Y99.398 Z10.4
G1 Z10.2
G1 E.8 F1800
; FEATURE: Inner wall
G1 F3673
M204 S6000
G1 X80.602 Y99.398 E.62349
G1 X80.602 Y80.602 E.62349
G1 X99.398 Y80.602 E.62349
G1 X99.398 Y99.338 E.6215
M204 S250
G1 X99.79 Y99.79 F42000
; FEATURE: Outer wall
; LINE_WIDTH: 0.42
G1 F3673
M204 S5000
G1 X80.21 Y99.79 E.60164
G1 X80.21 Y80.21 E.60164
G1 X99.79 Y80.21 E.60164
G1 X99.79 Y99.73 E.5998
; WIPE_START
G1 F12000
M204 S6000
G1 X97.79 Y99.736 E-.76
; WIPE_END
G1 E-.04 F1800
M204 S10000
G17
G3 Z10.6 I1.217 J0 P1  F42000
;===================== date: 20250206 =====================

; don't support timelapse gcode in spiral_mode and by object sequence for I3 structure printer
; SKIPPABLE_START
; SKIPTYPE: timelapse
M622.1 S1 ; for prev firmware, default turned on
M1002 judge_flag timelapse_record_flag
M622 J1
G92 E0
G1 Z10.6
G1 X0 Y90 F18000 ; move to safe pos
G1 X-13.0 F3000 ; move to safe pos
M400
M1004 S5 P1  ; external shutter
M400 P300
M971 S11 C11 O0
G92 E0
G1 X0 F18000
M623

; SKIPTYPE: head_wrap_detect
M622.1 S1
M1002 judge_flag g39_3rd_layer_detect_flag
M622 J1
    ; enable nozzle clog detect at 3rd layer
    


    M622.1 S1
    M1002 judge_flag g39_detection_flag
    M622 J1
      
        M622.1 S0
        M1002 judge_flag g39_mass_exceed_flag
        M622 J1
        
            G392 S0
            M400
            G90
            M83
            M204 S5000
            G0 Z10.6 F4000
            G39.3 S1
            G0 Z10.6 F4000
            G392 S0
          
        M623
    
    M623
M623
; SKIPPABLE_END




G1 X80.95 Y85.326 F42000
G1 Z10.2
G1 E.8 F1800
; FEATURE: Sparse infill
; LINE_WIDTH: 0.45
G1 F3673
M204 S6000
G1 X80.95 Y83.698 E.05401
G1 X83.698 Y80.95 E.12889
G1 X80.95 Y80.95 E.09114
G1 X99.05 Y99.05 E.84908
G1 X99.05 Y96.302 E.09114
G1 X96.302 Y99.05 E.12889
G1 X91.374 Y99.05 E.16349
G1 X80.95 Y88.626 E.48898
G1 X80.95 Y91.374 E.09114
G1 X91.374 Y80.95 E.48898
G1 X88.626 Y80.95 E.09114
G1 X99.05 Y91.374 E.48898
G1 X99.05 Y88.626 E.09114
G1 X88.626 Y99.05 E.48898
G1 X83.698 Y99.05 E.16349
G1 X80.95 Y96.302 E.12889
G1 X80.95 Y99.05 E.09114
G1 X99.05 Y80.95 E.84908
G1 X96.302 Y80.95 E.09114
G1 X99.05 Y83.698 E.12889
G1 X99.05 Y85.326 E.05401
; CHANGE_LAYER
; Z_HEIGHT: 10.4
; LAYER_HEIGHT: 0.2
; WIPE_START
G1 F15476.087
G1 X99.05 Y83.698 E-.61876
G1 X98.787 Y83.435 E-.14124
; WIPE_END
G1 E-.04 F1800
; layer num/total_layer_count: 52/100
; update layer progress
M73 L52
M991 S0 P51 ;notify layer change
; OBJECT_ID: 15
M204 S10000
G17
G3 Z10.6 I-1.216 J.047 P1  F42000
G1 X99.398 Y99.398 Z10.6
G1 Z10.4
M73 P64 R6
G1 E.8 F1800
; FEATURE: Inner wall
G1 F3683
M204 S6000
G1 X80.602 Y99.398 E.62349
G1 X80.602 Y80.602 E.62349
G1 X99.398 Y80.602 E.62349
G1 X99.398 Y99.338 E.6215
M204 S250
G1 X99.79 Y99.79 F42000
; FEATURE: Outer wall
; LINE_WIDTH: 0.42
G1 F3683
M204 S5000
G1 X80.21 Y99.79 E.60164
G1 X80.21 Y80.21 E.60164
G1 X99.79 Y80.21 E.60164
G1 X99.79 Y99.73 E.5998
; WIPE_START
G1 F12000
M204 S6000
G1 X97.79 Y99.736 E-.76
; WIPE_END
G1 E-.04 F1800
M204 S10000
G17
G3 Z10.8 I1.217 J0 P1  F42000
;===================== date: 20250206 =====================

; don't support timelapse gcode in spiral_mode and by object sequence for I3 structure printer
; SKIPPABLE_START
; SKIPTYPE: timelapse
M622.1 S1 ; for prev firmware, default turned on
M1002 judge_flag timelapse_record_flag
M622 J1
G92 E0
G1 Z10.8
G1 X0 Y90 F18000 ; move to safe pos
G1 X-13.0 F3000 ; move to safe pos
M400
M1004 S5 P1  ; external shutter
M400 P300
M971 S11 C11 O0
G92 E0
G1 X0 F18000
M623

; SKIPTYPE: head_wrap_detect
M622.1 S1
M1002 judge_flag g39_3rd_layer_detect_flag
M622 J1
    ; enable nozzle clog detect at 3rd layer
    


    M622.1 S1
    M1002 judge_flag g39_detection_flag
    M622 J1
      
        M622.1 S0
        M1002 judge_flag g39_mass_exceed_flag
        M622 J1
        
            G392 S0
            M400
            G90
            M83
            M204 S5000
            G0 Z10.8 F4000
            G39.3 S1
            G0 Z10.8 F4000
            G392 S0
          
        M623
    
    M623
M623
; SKIPPABLE_END




G1 X99.05 Y85.326 F42000
G1 Z10.4
G1 E.8 F1800
; FEATURE: Sparse infill
; LINE_WIDTH: 0.45
G1 F3683
M204 S6000
G1 X99.05 Y83.698 E.05401
G1 X96.302 Y80.95 E.12889
G1 X99.05 Y80.95 E.09114
G1 X80.95 Y99.05 E.84908
G1 X80.95 Y96.302 E.09114
G1 X83.698 Y99.05 E.12889
G1 X88.626 Y99.05 E.16349
G1 X99.05 Y88.626 E.48898
G1 X99.05 Y91.374 E.09114
G1 X88.626 Y80.95 E.48898
G1 X91.374 Y80.95 E.09114
G1 X80.95 Y91.374 E.48898
G1 X80.95 Y88.626 E.09114
G1 X91.374 Y99.05 E.48898
G1 X96.302 Y99.05 E.16349
G1 X99.05 Y96.302 E.12889
G1 X99.05 Y99.05 E.09114
G1 X80.95 Y80.95 E.84908
G1 X83.698 Y80.95 E.09114
G1 X80.95 Y83.698 E.12889
G1 X80.95 Y85.326 E.05401
; CHANGE_LAYER
; Z_HEIGHT: 10.6
; LAYER_HEIGHT: 0.200001
; WIPE_START
G1 F15476.087
G1 X80.95 Y83.698 E-.61876
G1 X81.213 Y83.435 E-.14124
; WIPE_END
G1 E-.04 F1800
; layer num/total_layer_count: 53/100
; update layer progress
M73 L53
M991 S0 P52 ;notify layer change
; OBJECT_ID: 15
M204 S10000
G17
G3 Z10.8 I-.803 J.915 P1  F42000
G1 X99.398 Y99.398 Z10.8
G1 Z10.6
G1 E.8 F1800
; FEATURE: Inner wall
G1 F3673
M204 S6000
G1 X80.602 Y99.398 E.62349
G1 X80.602 Y80.602 E.62349
G1 X99.398 Y80.602 E.62349
G1 X99.398 Y99.338 E.6215
M204 S250
G1 X99.79 Y99.79 F42000
; FEATURE: Outer wall
; LINE_WIDTH: 0.42
G1 F3673
M204 S5000
G1 X80.21 Y99.79 E.60164
G1 X80.21 Y80.21 E.60164
G1 X99.79 Y80.21 E.60164
G1 X99.79 Y99.73 E.5998
; WIPE_START
G1 F12000
M204 S6000
G1 X97.79 Y99.736 E-.76
; WIPE_END
G1 E-.04 F1800
M204 S10000
G17
G3 Z11 I1.217 J0 P1  F42000
;===================== date: 20250206 =====================

; don't support timelapse gcode in spiral_mode and by object sequence for I3 structure printer
; SKIPPABLE_START
; SKIPTYPE: timelapse
M622.1 S1 ; for prev firmware, default turned on
M1002 judge_flag timelapse_record_flag
M622 J1
G92 E0
G1 Z11
G1 X0 Y90 F18000 ; move to safe pos
G1 X-13.0 F3000 ; move to safe pos
M400
M1004 S5 P1  ; external shutter
M400 P300
M971 S11 C11 O0
G92 E0
G1 X0 F18000
M623

; SKIPTYPE: head_wrap_detect
M622.1 S1
M1002 judge_flag g39_3rd_layer_detect_flag
M622 J1
    ; enable nozzle clog detect at 3rd layer
    


    M622.1 S1
    M1002 judge_flag g39_detection_flag
    M622 J1
      
        M622.1 S0
        M1002 judge_flag g39_mass_exceed_flag
        M622 J1
        
            G392 S0
            M400
            G90
            M83
            M204 S5000
            G0 Z11 F4000
            G39.3 S1
            G0 Z11 F4000
            G392 S0
          
        M623
    
    M623
M623
; SKIPPABLE_END




G1 X80.95 Y85.326 F42000
G1 Z10.6
G1 E.8 F1800
; FEATURE: Sparse infill
; LINE_WIDTH: 0.45
G1 F3673
M204 S6000
G1 X80.95 Y83.698 E.05401
G1 X83.698 Y80.95 E.12889
G1 X80.95 Y80.95 E.09114
G1 X99.05 Y99.05 E.84908
G1 X99.05 Y96.302 E.09114
G1 X96.302 Y99.05 E.12889
G1 X91.374 Y99.05 E.16349
G1 X80.95 Y88.626 E.48898
G1 X80.95 Y91.374 E.09114
G1 X91.374 Y80.95 E.48898
G1 X88.626 Y80.95 E.09114
M73 P65 R6
G1 X99.05 Y91.374 E.48898
G1 X99.05 Y88.626 E.09114
G1 X88.626 Y99.05 E.48898
G1 X83.698 Y99.05 E.16349
G1 X80.95 Y96.302 E.12889
G1 X80.95 Y99.05 E.09114
G1 X99.05 Y80.95 E.84908
G1 X96.302 Y80.95 E.09114
G1 X99.05 Y83.698 E.12889
G1 X99.05 Y85.326 E.05401
; CHANGE_LAYER
; Z_HEIGHT: 10.8
; LAYER_HEIGHT: 0.2
; WIPE_START
G1 F15476.087
G1 X99.05 Y83.698 E-.61876
G1 X98.787 Y83.435 E-.14124
; WIPE_END
G1 E-.04 F1800
; layer num/total_layer_count: 54/100
; update layer progress
M73 L54
M991 S0 P53 ;notify layer change
; OBJECT_ID: 15
M204 S10000
G17
G3 Z11 I-1.216 J.047 P1  F42000
G1 X99.398 Y99.398 Z11
G1 Z10.8
G1 E.8 F1800
; FEATURE: Inner wall
G1 F3683
M204 S6000
G1 X80.602 Y99.398 E.62349
G1 X80.602 Y80.602 E.62349
G1 X99.398 Y80.602 E.62349
G1 X99.398 Y99.338 E.6215
M204 S250
G1 X99.79 Y99.79 F42000
; FEATURE: Outer wall
; LINE_WIDTH: 0.42
G1 F3683
M204 S5000
G1 X80.21 Y99.79 E.60164
G1 X80.21 Y80.21 E.60164
G1 X99.79 Y80.21 E.60164
G1 X99.79 Y99.73 E.5998
; WIPE_START
G1 F12000
M204 S6000
G1 X97.79 Y99.736 E-.76
; WIPE_END
G1 E-.04 F1800
M204 S10000
G17
G3 Z11.2 I1.217 J0 P1  F42000
;===================== date: 20250206 =====================

; don't support timelapse gcode in spiral_mode and by object sequence for I3 structure printer
; SKIPPABLE_START
; SKIPTYPE: timelapse
M622.1 S1 ; for prev firmware, default turned on
M1002 judge_flag timelapse_record_flag
M622 J1
G92 E0
G1 Z11.2
G1 X0 Y90 F18000 ; move to safe pos
G1 X-13.0 F3000 ; move to safe pos
M400
M1004 S5 P1  ; external shutter
M400 P300
M971 S11 C11 O0
G92 E0
G1 X0 F18000
M623

; SKIPTYPE: head_wrap_detect
M622.1 S1
M1002 judge_flag g39_3rd_layer_detect_flag
M622 J1
    ; enable nozzle clog detect at 3rd layer
    


    M622.1 S1
    M1002 judge_flag g39_detection_flag
    M622 J1
      
        M622.1 S0
        M1002 judge_flag g39_mass_exceed_flag
        M622 J1
        
            G392 S0
            M400
            G90
            M83
            M204 S5000
            G0 Z11.2 F4000
            G39.3 S1
            G0 Z11.2 F4000
            G392 S0
          
        M623
    
    M623
M623
; SKIPPABLE_END




G1 X99.05 Y85.326 F42000
G1 Z10.8
G1 E.8 F1800
; FEATURE: Sparse infill
; LINE_WIDTH: 0.45
G1 F3683
M204 S6000
G1 X99.05 Y83.698 E.05401
G1 X96.302 Y80.95 E.12889
G1 X99.05 Y80.95 E.09114
G1 X80.95 Y99.05 E.84908
G1 X80.95 Y96.302 E.09114
G1 X83.698 Y99.05 E.12889
G1 X88.626 Y99.05 E.16349
G1 X99.05 Y88.626 E.48898
G1 X99.05 Y91.374 E.09114
G1 X88.626 Y80.95 E.48898
G1 X91.374 Y80.95 E.09114
G1 X80.95 Y91.374 E.48898
G1 X80.95 Y88.626 E.09114
G1 X91.374 Y99.05 E.48898
G1 X96.302 Y99.05 E.16349
G1 X99.05 Y96.302 E.12889
G1 X99.05 Y99.05 E.09114
G1 X80.95 Y80.95 E.84908
G1 X83.698 Y80.95 E.09114
G1 X80.95 Y83.698 E.12889
G1 X80.95 Y85.326 E.05401
; CHANGE_LAYER
; Z_HEIGHT: 11
; LAYER_HEIGHT: 0.2
; WIPE_START
G1 F15476.087
G1 X80.95 Y83.698 E-.61876
G1 X81.213 Y83.435 E-.14124
; WIPE_END
G1 E-.04 F1800
; layer num/total_layer_count: 55/100
; update layer progress
M73 L55
M991 S0 P54 ;notify layer change
; OBJECT_ID: 15
M204 S10000
G17
G3 Z11.2 I-.803 J.915 P1  F42000
G1 X99.398 Y99.398 Z11.2
G1 Z11
G1 E.8 F1800
; FEATURE: Inner wall
G1 F3673
M204 S6000
G1 X80.602 Y99.398 E.62349
G1 X80.602 Y80.602 E.62349
G1 X99.398 Y80.602 E.62349
G1 X99.398 Y99.338 E.6215
M204 S250
G1 X99.79 Y99.79 F42000
; FEATURE: Outer wall
; LINE_WIDTH: 0.42
G1 F3673
M204 S5000
G1 X80.21 Y99.79 E.60164
G1 X80.21 Y80.21 E.60164
G1 X99.79 Y80.21 E.60164
G1 X99.79 Y99.73 E.5998
; WIPE_START
G1 F12000
M204 S6000
G1 X97.79 Y99.736 E-.76
; WIPE_END
G1 E-.04 F1800
M204 S10000
G17
G3 Z11.4 I1.217 J0 P1  F42000
;===================== date: 20250206 =====================

; don't support timelapse gcode in spiral_mode and by object sequence for I3 structure printer
; SKIPPABLE_START
; SKIPTYPE: timelapse
M622.1 S1 ; for prev firmware, default turned on
M1002 judge_flag timelapse_record_flag
M622 J1
G92 E0
G1 Z11.4
G1 X0 Y90 F18000 ; move to safe pos
M73 P66 R6
G1 X-13.0 F3000 ; move to safe pos
M400
M1004 S5 P1  ; external shutter
M400 P300
M971 S11 C11 O0
G92 E0
G1 X0 F18000
M623

; SKIPTYPE: head_wrap_detect
M622.1 S1
M1002 judge_flag g39_3rd_layer_detect_flag
M622 J1
    ; enable nozzle clog detect at 3rd layer
    


    M622.1 S1
    M1002 judge_flag g39_detection_flag
    M622 J1
      
        M622.1 S0
        M1002 judge_flag g39_mass_exceed_flag
        M622 J1
        
            G392 S0
            M400
            G90
            M83
            M204 S5000
            G0 Z11.4 F4000
            G39.3 S1
            G0 Z11.4 F4000
            G392 S0
          
        M623
    
    M623
M623
; SKIPPABLE_END




G1 X80.95 Y85.326 F42000
G1 Z11
G1 E.8 F1800
; FEATURE: Sparse infill
; LINE_WIDTH: 0.45
G1 F3673
M204 S6000
G1 X80.95 Y83.698 E.05401
G1 X83.698 Y80.95 E.12889
G1 X80.95 Y80.95 E.09114
G1 X99.05 Y99.05 E.84908
G1 X99.05 Y96.302 E.09114
G1 X96.302 Y99.05 E.12889
G1 X91.374 Y99.05 E.16349
G1 X80.95 Y88.626 E.48898
G1 X80.95 Y91.374 E.09114
G1 X91.374 Y80.95 E.48898
G1 X88.626 Y80.95 E.09114
G1 X99.05 Y91.374 E.48898
G1 X99.05 Y88.626 E.09114
G1 X88.626 Y99.05 E.48898
G1 X83.698 Y99.05 E.16349
G1 X80.95 Y96.302 E.12889
G1 X80.95 Y99.05 E.09114
G1 X99.05 Y80.95 E.84908
G1 X96.302 Y80.95 E.09114
G1 X99.05 Y83.698 E.12889
G1 X99.05 Y85.326 E.05401
; CHANGE_LAYER
; Z_HEIGHT: 11.2
; LAYER_HEIGHT: 0.2
; WIPE_START
G1 F15476.087
G1 X99.05 Y83.698 E-.61876
G1 X98.787 Y83.435 E-.14124
; WIPE_END
G1 E-.04 F1800
; layer num/total_layer_count: 56/100
; update layer progress
M73 L56
M991 S0 P55 ;notify layer change
; OBJECT_ID: 15
M204 S10000
G17
G3 Z11.4 I-1.216 J.047 P1  F42000
G1 X99.398 Y99.398 Z11.4
G1 Z11.2
G1 E.8 F1800
; FEATURE: Inner wall
G1 F3683
M204 S6000
G1 X80.602 Y99.398 E.62349
G1 X80.602 Y80.602 E.62349
G1 X99.398 Y80.602 E.62349
G1 X99.398 Y99.338 E.6215
M204 S250
G1 X99.79 Y99.79 F42000
; FEATURE: Outer wall
; LINE_WIDTH: 0.42
G1 F3683
M204 S5000
G1 X80.21 Y99.79 E.60164
G1 X80.21 Y80.21 E.60164
G1 X99.79 Y80.21 E.60164
G1 X99.79 Y99.73 E.5998
; WIPE_START
G1 F12000
M204 S6000
G1 X97.79 Y99.736 E-.76
; WIPE_END
G1 E-.04 F1800
M204 S10000
G17
G3 Z11.6 I1.217 J0 P1  F42000
;===================== date: 20250206 =====================

; don't support timelapse gcode in spiral_mode and by object sequence for I3 structure printer
; SKIPPABLE_START
; SKIPTYPE: timelapse
M622.1 S1 ; for prev firmware, default turned on
M1002 judge_flag timelapse_record_flag
M622 J1
G92 E0
G1 Z11.6
G1 X0 Y90 F18000 ; move to safe pos
G1 X-13.0 F3000 ; move to safe pos
M400
M1004 S5 P1  ; external shutter
M400 P300
M971 S11 C11 O0
G92 E0
G1 X0 F18000
M623

; SKIPTYPE: head_wrap_detect
M622.1 S1
M1002 judge_flag g39_3rd_layer_detect_flag
M622 J1
    ; enable nozzle clog detect at 3rd layer
    


    M622.1 S1
    M1002 judge_flag g39_detection_flag
    M622 J1
      
        M622.1 S0
        M1002 judge_flag g39_mass_exceed_flag
        M622 J1
        
            G392 S0
            M400
            G90
            M83
            M204 S5000
            G0 Z11.6 F4000
            G39.3 S1
            G0 Z11.6 F4000
            G392 S0
          
        M623
    
    M623
M623
; SKIPPABLE_END




G1 X99.05 Y85.326 F42000
G1 Z11.2
G1 E.8 F1800
; FEATURE: Sparse infill
; LINE_WIDTH: 0.45
G1 F3683
M204 S6000
G1 X99.05 Y83.698 E.05401
G1 X96.302 Y80.95 E.12889
G1 X99.05 Y80.95 E.09114
G1 X80.95 Y99.05 E.84908
G1 X80.95 Y96.302 E.09114
G1 X83.698 Y99.05 E.12889
G1 X88.626 Y99.05 E.16349
G1 X99.05 Y88.626 E.48898
G1 X99.05 Y91.374 E.09114
G1 X88.626 Y80.95 E.48898
G1 X91.374 Y80.95 E.09114
G1 X80.95 Y91.374 E.48898
G1 X80.95 Y88.626 E.09114
G1 X91.374 Y99.05 E.48898
G1 X96.302 Y99.05 E.16349
G1 X99.05 Y96.302 E.12889
G1 X99.05 Y99.05 E.09114
G1 X80.95 Y80.95 E.84908
G1 X83.698 Y80.95 E.09114
G1 X80.95 Y83.698 E.12889
G1 X80.95 Y85.326 E.05401
; CHANGE_LAYER
; Z_HEIGHT: 11.4
; LAYER_HEIGHT: 0.2
; WIPE_START
G1 F15476.087
G1 X80.95 Y83.698 E-.61876
G1 X81.213 Y83.435 E-.14124
; WIPE_END
G1 E-.04 F1800
; layer num/total_layer_count: 57/100
; update layer progress
M73 L57
M991 S0 P56 ;notify layer change
; OBJECT_ID: 15
M204 S10000
G17
G3 Z11.6 I-.803 J.915 P1  F42000
M73 P67 R6
G1 X99.398 Y99.398 Z11.6
G1 Z11.4
G1 E.8 F1800
; FEATURE: Inner wall
G1 F3673
M204 S6000
G1 X80.602 Y99.398 E.62349
G1 X80.602 Y80.602 E.62349
G1 X99.398 Y80.602 E.62349
G1 X99.398 Y99.338 E.6215
M204 S250
G1 X99.79 Y99.79 F42000
; FEATURE: Outer wall
; LINE_WIDTH: 0.42
G1 F3673
M204 S5000
G1 X80.21 Y99.79 E.60164
G1 X80.21 Y80.21 E.60164
G1 X99.79 Y80.21 E.60164
G1 X99.79 Y99.73 E.5998
; WIPE_START
G1 F12000
M204 S6000
G1 X97.79 Y99.736 E-.76
; WIPE_END
G1 E-.04 F1800
M204 S10000
G17
G3 Z11.8 I1.217 J0 P1  F42000
;===================== date: 20250206 =====================

; don't support timelapse gcode in spiral_mode and by object sequence for I3 structure printer
; SKIPPABLE_START
; SKIPTYPE: timelapse
M622.1 S1 ; for prev firmware, default turned on
M1002 judge_flag timelapse_record_flag
M622 J1
G92 E0
G1 Z11.8
G1 X0 Y90 F18000 ; move to safe pos
G1 X-13.0 F3000 ; move to safe pos
M400
M1004 S5 P1  ; external shutter
M400 P300
M971 S11 C11 O0
G92 E0
G1 X0 F18000
M623

; SKIPTYPE: head_wrap_detect
M622.1 S1
M1002 judge_flag g39_3rd_layer_detect_flag
M622 J1
    ; enable nozzle clog detect at 3rd layer
    


    M622.1 S1
    M1002 judge_flag g39_detection_flag
    M622 J1
      
        M622.1 S0
        M1002 judge_flag g39_mass_exceed_flag
        M622 J1
        
            G392 S0
            M400
            G90
            M83
            M204 S5000
            G0 Z11.8 F4000
            G39.3 S1
            G0 Z11.8 F4000
            G392 S0
          
        M623
    
    M623
M623
; SKIPPABLE_END




G1 X80.95 Y85.326 F42000
G1 Z11.4
G1 E.8 F1800
; FEATURE: Sparse infill
; LINE_WIDTH: 0.45
G1 F3673
M204 S6000
G1 X80.95 Y83.698 E.05401
G1 X83.698 Y80.95 E.12889
G1 X80.95 Y80.95 E.09114
G1 X99.05 Y99.05 E.84908
G1 X99.05 Y96.302 E.09114
G1 X96.302 Y99.05 E.12889
G1 X91.374 Y99.05 E.16349
G1 X80.95 Y88.626 E.48898
G1 X80.95 Y91.374 E.09114
G1 X91.374 Y80.95 E.48898
G1 X88.626 Y80.95 E.09114
G1 X99.05 Y91.374 E.48898
G1 X99.05 Y88.626 E.09114
G1 X88.626 Y99.05 E.48898
G1 X83.698 Y99.05 E.16349
G1 X80.95 Y96.302 E.12889
G1 X80.95 Y99.05 E.09114
G1 X99.05 Y80.95 E.84908
G1 X96.302 Y80.95 E.09114
G1 X99.05 Y83.698 E.12889
G1 X99.05 Y85.326 E.05401
; CHANGE_LAYER
; Z_HEIGHT: 11.6
; LAYER_HEIGHT: 0.200001
; WIPE_START
G1 F15476.087
G1 X99.05 Y83.698 E-.61876
G1 X98.787 Y83.435 E-.14124
; WIPE_END
G1 E-.04 F1800
; layer num/total_layer_count: 58/100
; update layer progress
M73 L58
M991 S0 P57 ;notify layer change
; OBJECT_ID: 15
M204 S10000
G17
G3 Z11.8 I-1.216 J.047 P1  F42000
G1 X99.398 Y99.398 Z11.8
G1 Z11.6
G1 E.8 F1800
; FEATURE: Inner wall
G1 F3683
M204 S6000
G1 X80.602 Y99.398 E.62349
G1 X80.602 Y80.602 E.62349
G1 X99.398 Y80.602 E.62349
G1 X99.398 Y99.338 E.6215
M204 S250
G1 X99.79 Y99.79 F42000
; FEATURE: Outer wall
; LINE_WIDTH: 0.42
G1 F3683
M204 S5000
G1 X80.21 Y99.79 E.60164
G1 X80.21 Y80.21 E.60164
G1 X99.79 Y80.21 E.60164
G1 X99.79 Y99.73 E.5998
; WIPE_START
G1 F12000
M204 S6000
G1 X97.79 Y99.736 E-.76
; WIPE_END
G1 E-.04 F1800
M204 S10000
G17
G3 Z12 I1.217 J0 P1  F42000
;===================== date: 20250206 =====================

; don't support timelapse gcode in spiral_mode and by object sequence for I3 structure printer
; SKIPPABLE_START
; SKIPTYPE: timelapse
M622.1 S1 ; for prev firmware, default turned on
M1002 judge_flag timelapse_record_flag
M622 J1
G92 E0
G1 Z12
G1 X0 Y90 F18000 ; move to safe pos
G1 X-13.0 F3000 ; move to safe pos
M400
M1004 S5 P1  ; external shutter
M400 P300
M971 S11 C11 O0
G92 E0
G1 X0 F18000
M623

; SKIPTYPE: head_wrap_detect
M622.1 S1
M1002 judge_flag g39_3rd_layer_detect_flag
M622 J1
    ; enable nozzle clog detect at 3rd layer
    


    M622.1 S1
    M1002 judge_flag g39_detection_flag
    M622 J1
      
        M622.1 S0
        M1002 judge_flag g39_mass_exceed_flag
        M622 J1
        
            G392 S0
            M400
            G90
            M83
            M204 S5000
            G0 Z12 F4000
            G39.3 S1
            G0 Z12 F4000
            G392 S0
          
        M623
    
    M623
M623
; SKIPPABLE_END




G1 X99.05 Y85.326 F42000
G1 Z11.6
G1 E.8 F1800
; FEATURE: Sparse infill
; LINE_WIDTH: 0.45
G1 F3683
M204 S6000
G1 X99.05 Y83.698 E.05401
G1 X96.302 Y80.95 E.12889
G1 X99.05 Y80.95 E.09114
G1 X80.95 Y99.05 E.84908
G1 X80.95 Y96.302 E.09114
G1 X83.698 Y99.05 E.12889
G1 X88.626 Y99.05 E.16349
G1 X99.05 Y88.626 E.48898
G1 X99.05 Y91.374 E.09114
G1 X88.626 Y80.95 E.48898
G1 X91.374 Y80.95 E.09114
G1 X80.95 Y91.374 E.48898
G1 X80.95 Y88.626 E.09114
G1 X91.374 Y99.05 E.48898
G1 X96.302 Y99.05 E.16349
M73 P68 R6
G1 X99.05 Y96.302 E.12889
G1 X99.05 Y99.05 E.09114
G1 X80.95 Y80.95 E.84908
G1 X83.698 Y80.95 E.09114
G1 X80.95 Y83.698 E.12889
G1 X80.95 Y85.326 E.05401
; CHANGE_LAYER
; Z_HEIGHT: 11.8
; LAYER_HEIGHT: 0.2
; WIPE_START
G1 F15476.087
M73 P68 R5
G1 X80.95 Y83.698 E-.61876
G1 X81.213 Y83.435 E-.14124
; WIPE_END
G1 E-.04 F1800
; layer num/total_layer_count: 59/100
; update layer progress
M73 L59
M991 S0 P58 ;notify layer change
; OBJECT_ID: 15
M204 S10000
G17
G3 Z12 I-.803 J.915 P1  F42000
G1 X99.398 Y99.398 Z12
G1 Z11.8
G1 E.8 F1800
; FEATURE: Inner wall
G1 F3673
M204 S6000
G1 X80.602 Y99.398 E.62349
G1 X80.602 Y80.602 E.62349
G1 X99.398 Y80.602 E.62349
G1 X99.398 Y99.338 E.6215
M204 S250
G1 X99.79 Y99.79 F42000
; FEATURE: Outer wall
; LINE_WIDTH: 0.42
G1 F3673
M204 S5000
G1 X80.21 Y99.79 E.60164
G1 X80.21 Y80.21 E.60164
G1 X99.79 Y80.21 E.60164
G1 X99.79 Y99.73 E.5998
; WIPE_START
G1 F12000
M204 S6000
G1 X97.79 Y99.736 E-.76
; WIPE_END
G1 E-.04 F1800
M204 S10000
G17
G3 Z12.2 I1.217 J0 P1  F42000
;===================== date: 20250206 =====================

; don't support timelapse gcode in spiral_mode and by object sequence for I3 structure printer
; SKIPPABLE_START
; SKIPTYPE: timelapse
M622.1 S1 ; for prev firmware, default turned on
M1002 judge_flag timelapse_record_flag
M622 J1
G92 E0
G1 Z12.2
G1 X0 Y90 F18000 ; move to safe pos
G1 X-13.0 F3000 ; move to safe pos
M400
M1004 S5 P1  ; external shutter
M400 P300
M971 S11 C11 O0
G92 E0
G1 X0 F18000
M623

; SKIPTYPE: head_wrap_detect
M622.1 S1
M1002 judge_flag g39_3rd_layer_detect_flag
M622 J1
    ; enable nozzle clog detect at 3rd layer
    


    M622.1 S1
    M1002 judge_flag g39_detection_flag
    M622 J1
      
        M622.1 S0
        M1002 judge_flag g39_mass_exceed_flag
        M622 J1
        
            G392 S0
            M400
            G90
            M83
            M204 S5000
            G0 Z12.2 F4000
            G39.3 S1
            G0 Z12.2 F4000
            G392 S0
          
        M623
    
    M623
M623
; SKIPPABLE_END




G1 X80.95 Y85.326 F42000
G1 Z11.8
G1 E.8 F1800
; FEATURE: Sparse infill
; LINE_WIDTH: 0.45
G1 F3673
M204 S6000
G1 X80.95 Y83.698 E.05401
G1 X83.698 Y80.95 E.12889
G1 X80.95 Y80.95 E.09114
G1 X99.05 Y99.05 E.84908
G1 X99.05 Y96.302 E.09114
G1 X96.302 Y99.05 E.12889
G1 X91.374 Y99.05 E.16349
G1 X80.95 Y88.626 E.48898
G1 X80.95 Y91.374 E.09114
G1 X91.374 Y80.95 E.48898
G1 X88.626 Y80.95 E.09114
G1 X99.05 Y91.374 E.48898
G1 X99.05 Y88.626 E.09114
G1 X88.626 Y99.05 E.48898
G1 X83.698 Y99.05 E.16349
G1 X80.95 Y96.302 E.12889
G1 X80.95 Y99.05 E.09114
G1 X99.05 Y80.95 E.84908
G1 X96.302 Y80.95 E.09114
G1 X99.05 Y83.698 E.12889
G1 X99.05 Y85.326 E.05401
; CHANGE_LAYER
; Z_HEIGHT: 12
; LAYER_HEIGHT: 0.2
; WIPE_START
G1 F15476.087
G1 X99.05 Y83.698 E-.61876
G1 X98.787 Y83.435 E-.14124
; WIPE_END
G1 E-.04 F1800
; layer num/total_layer_count: 60/100
; update layer progress
M73 L60
M991 S0 P59 ;notify layer change
; OBJECT_ID: 15
M204 S10000
G17
G3 Z12.2 I-1.216 J.047 P1  F42000
G1 X99.398 Y99.398 Z12.2
G1 Z12
G1 E.8 F1800
; FEATURE: Inner wall
G1 F3683
M204 S6000
G1 X80.602 Y99.398 E.62349
G1 X80.602 Y80.602 E.62349
G1 X99.398 Y80.602 E.62349
G1 X99.398 Y99.338 E.6215
M204 S250
G1 X99.79 Y99.79 F42000
; FEATURE: Outer wall
; LINE_WIDTH: 0.42
G1 F3683
M204 S5000
G1 X80.21 Y99.79 E.60164
G1 X80.21 Y80.21 E.60164
G1 X99.79 Y80.21 E.60164
G1 X99.79 Y99.73 E.5998
; WIPE_START
G1 F12000
M204 S6000
G1 X97.79 Y99.736 E-.76
; WIPE_END
G1 E-.04 F1800
M204 S10000
G17
G3 Z12.4 I1.217 J0 P1  F42000
;===================== date: 20250206 =====================

; don't support timelapse gcode in spiral_mode and by object sequence for I3 structure printer
; SKIPPABLE_START
; SKIPTYPE: timelapse
M622.1 S1 ; for prev firmware, default turned on
M1002 judge_flag timelapse_record_flag
M622 J1
G92 E0
G1 Z12.4
G1 X0 Y90 F18000 ; move to safe pos
M73 P69 R5
G1 X-13.0 F3000 ; move to safe pos
M400
M1004 S5 P1  ; external shutter
M400 P300
M971 S11 C11 O0
G92 E0
G1 X0 F18000
M623

; SKIPTYPE: head_wrap_detect
M622.1 S1
M1002 judge_flag g39_3rd_layer_detect_flag
M622 J1
    ; enable nozzle clog detect at 3rd layer
    


    M622.1 S1
    M1002 judge_flag g39_detection_flag
    M622 J1
      
        M622.1 S0
        M1002 judge_flag g39_mass_exceed_flag
        M622 J1
        
            G392 S0
            M400
            G90
            M83
            M204 S5000
            G0 Z12.4 F4000
            G39.3 S1
            G0 Z12.4 F4000
            G392 S0
          
        M623
    
    M623
M623
; SKIPPABLE_END




G1 X99.05 Y85.326 F42000
G1 Z12
G1 E.8 F1800
; FEATURE: Sparse infill
; LINE_WIDTH: 0.45
G1 F3683
M204 S6000
G1 X99.05 Y83.698 E.05401
G1 X96.302 Y80.95 E.12889
G1 X99.05 Y80.95 E.09114
G1 X80.95 Y99.05 E.84908
G1 X80.95 Y96.302 E.09114
G1 X83.698 Y99.05 E.12889
G1 X88.626 Y99.05 E.16349
G1 X99.05 Y88.626 E.48898
G1 X99.05 Y91.374 E.09114
G1 X88.626 Y80.95 E.48898
G1 X91.374 Y80.95 E.09114
G1 X80.95 Y91.374 E.48898
G1 X80.95 Y88.626 E.09114
G1 X91.374 Y99.05 E.48898
G1 X96.302 Y99.05 E.16349
G1 X99.05 Y96.302 E.12889
G1 X99.05 Y99.05 E.09114
G1 X80.95 Y80.95 E.84908
G1 X83.698 Y80.95 E.09114
G1 X80.95 Y83.698 E.12889
G1 X80.95 Y85.326 E.05401
; CHANGE_LAYER
; Z_HEIGHT: 12.2
; LAYER_HEIGHT: 0.2
; WIPE_START
G1 F15476.087
G1 X80.95 Y83.698 E-.61876
G1 X81.213 Y83.435 E-.14124
; WIPE_END
G1 E-.04 F1800
; layer num/total_layer_count: 61/100
; update layer progress
M73 L61
M991 S0 P60 ;notify layer change
; OBJECT_ID: 15
M204 S10000
G17
G3 Z12.4 I-.803 J.915 P1  F42000
G1 X99.398 Y99.398 Z12.4
G1 Z12.2
G1 E.8 F1800
; FEATURE: Inner wall
G1 F3673
M204 S6000
G1 X80.602 Y99.398 E.62349
G1 X80.602 Y80.602 E.62349
G1 X99.398 Y80.602 E.62349
G1 X99.398 Y99.338 E.6215
M204 S250
G1 X99.79 Y99.79 F42000
; FEATURE: Outer wall
; LINE_WIDTH: 0.42
G1 F3673
M204 S5000
G1 X80.21 Y99.79 E.60164
G1 X80.21 Y80.21 E.60164
G1 X99.79 Y80.21 E.60164
G1 X99.79 Y99.73 E.5998
; WIPE_START
G1 F12000
M204 S6000
G1 X97.79 Y99.736 E-.76
; WIPE_END
G1 E-.04 F1800
M204 S10000
G17
G3 Z12.6 I1.217 J0 P1  F42000
;===================== date: 20250206 =====================

; don't support timelapse gcode in spiral_mode and by object sequence for I3 structure printer
; SKIPPABLE_START
; SKIPTYPE: timelapse
M622.1 S1 ; for prev firmware, default turned on
M1002 judge_flag timelapse_record_flag
M622 J1
G92 E0
G1 Z12.6
G1 X0 Y90 F18000 ; move to safe pos
G1 X-13.0 F3000 ; move to safe pos
M400
M1004 S5 P1  ; external shutter
M400 P300
M971 S11 C11 O0
G92 E0
G1 X0 F18000
M623

; SKIPTYPE: head_wrap_detect
M622.1 S1
M1002 judge_flag g39_3rd_layer_detect_flag
M622 J1
    ; enable nozzle clog detect at 3rd layer
    


    M622.1 S1
    M1002 judge_flag g39_detection_flag
    M622 J1
      
        M622.1 S0
        M1002 judge_flag g39_mass_exceed_flag
        M622 J1
        
            G392 S0
            M400
            G90
            M83
            M204 S5000
            G0 Z12.6 F4000
            G39.3 S1
            G0 Z12.6 F4000
            G392 S0
          
        M623
    
    M623
M623
; SKIPPABLE_END




G1 X80.95 Y85.326 F42000
G1 Z12.2
G1 E.8 F1800
; FEATURE: Sparse infill
; LINE_WIDTH: 0.45
G1 F3673
M204 S6000
G1 X80.95 Y83.698 E.05401
G1 X83.698 Y80.95 E.12889
G1 X80.95 Y80.95 E.09114
G1 X99.05 Y99.05 E.84908
G1 X99.05 Y96.302 E.09114
G1 X96.302 Y99.05 E.12889
G1 X91.374 Y99.05 E.16349
G1 X80.95 Y88.626 E.48898
G1 X80.95 Y91.374 E.09114
G1 X91.374 Y80.95 E.48898
G1 X88.626 Y80.95 E.09114
G1 X99.05 Y91.374 E.48898
G1 X99.05 Y88.626 E.09114
G1 X88.626 Y99.05 E.48898
G1 X83.698 Y99.05 E.16349
G1 X80.95 Y96.302 E.12889
G1 X80.95 Y99.05 E.09114
G1 X99.05 Y80.95 E.84908
G1 X96.302 Y80.95 E.09114
G1 X99.05 Y83.698 E.12889
G1 X99.05 Y85.326 E.05401
; CHANGE_LAYER
; Z_HEIGHT: 12.4
; LAYER_HEIGHT: 0.2
; WIPE_START
G1 F15476.087
G1 X99.05 Y83.698 E-.61876
G1 X98.787 Y83.435 E-.14124
; WIPE_END
G1 E-.04 F1800
; layer num/total_layer_count: 62/100
; update layer progress
M73 L62
M991 S0 P61 ;notify layer change
; OBJECT_ID: 15
M204 S10000
G17
G3 Z12.6 I-1.216 J.047 P1  F42000
G1 X99.398 Y99.398 Z12.6
G1 Z12.4
M73 P70 R5
G1 E.8 F1800
; FEATURE: Inner wall
G1 F3683
M204 S6000
G1 X80.602 Y99.398 E.62349
G1 X80.602 Y80.602 E.62349
G1 X99.398 Y80.602 E.62349
G1 X99.398 Y99.338 E.6215
M204 S250
G1 X99.79 Y99.79 F42000
; FEATURE: Outer wall
; LINE_WIDTH: 0.42
G1 F3683
M204 S5000
G1 X80.21 Y99.79 E.60164
G1 X80.21 Y80.21 E.60164
G1 X99.79 Y80.21 E.60164
G1 X99.79 Y99.73 E.5998
; WIPE_START
G1 F12000
M204 S6000
G1 X97.79 Y99.736 E-.76
; WIPE_END
G1 E-.04 F1800
M204 S10000
G17
G3 Z12.8 I1.217 J0 P1  F42000
;===================== date: 20250206 =====================

; don't support timelapse gcode in spiral_mode and by object sequence for I3 structure printer
; SKIPPABLE_START
; SKIPTYPE: timelapse
M622.1 S1 ; for prev firmware, default turned on
M1002 judge_flag timelapse_record_flag
M622 J1
G92 E0
G1 Z12.8
G1 X0 Y90 F18000 ; move to safe pos
G1 X-13.0 F3000 ; move to safe pos
M400
M1004 S5 P1  ; external shutter
M400 P300
M971 S11 C11 O0
G92 E0
G1 X0 F18000
M623

; SKIPTYPE: head_wrap_detect
M622.1 S1
M1002 judge_flag g39_3rd_layer_detect_flag
M622 J1
    ; enable nozzle clog detect at 3rd layer
    


    M622.1 S1
    M1002 judge_flag g39_detection_flag
    M622 J1
      
        M622.1 S0
        M1002 judge_flag g39_mass_exceed_flag
        M622 J1
        
            G392 S0
            M400
            G90
            M83
            M204 S5000
            G0 Z12.8 F4000
            G39.3 S1
            G0 Z12.8 F4000
            G392 S0
          
        M623
    
    M623
M623
; SKIPPABLE_END




G1 X99.05 Y85.326 F42000
G1 Z12.4
G1 E.8 F1800
; FEATURE: Sparse infill
; LINE_WIDTH: 0.45
G1 F3683
M204 S6000
G1 X99.05 Y83.698 E.05401
G1 X96.302 Y80.95 E.12889
G1 X99.05 Y80.95 E.09114
G1 X80.95 Y99.05 E.84908
G1 X80.95 Y96.302 E.09114
G1 X83.698 Y99.05 E.12889
G1 X88.626 Y99.05 E.16349
G1 X99.05 Y88.626 E.48898
G1 X99.05 Y91.374 E.09114
G1 X88.626 Y80.95 E.48898
G1 X91.374 Y80.95 E.09114
G1 X80.95 Y91.374 E.48898
G1 X80.95 Y88.626 E.09114
G1 X91.374 Y99.05 E.48898
G1 X96.302 Y99.05 E.16349
G1 X99.05 Y96.302 E.12889
G1 X99.05 Y99.05 E.09114
G1 X80.95 Y80.95 E.84908
G1 X83.698 Y80.95 E.09114
G1 X80.95 Y83.698 E.12889
G1 X80.95 Y85.326 E.05401
; CHANGE_LAYER
; Z_HEIGHT: 12.6
; LAYER_HEIGHT: 0.200001
; WIPE_START
G1 F15476.087
G1 X80.95 Y83.698 E-.61876
G1 X81.213 Y83.435 E-.14124
; WIPE_END
G1 E-.04 F1800
; layer num/total_layer_count: 63/100
; update layer progress
M73 L63
M991 S0 P62 ;notify layer change
; OBJECT_ID: 15
M204 S10000
G17
G3 Z12.8 I-.803 J.915 P1  F42000
G1 X99.398 Y99.398 Z12.8
G1 Z12.6
G1 E.8 F1800
; FEATURE: Inner wall
G1 F3673
M204 S6000
G1 X80.602 Y99.398 E.62349
G1 X80.602 Y80.602 E.62349
G1 X99.398 Y80.602 E.62349
G1 X99.398 Y99.338 E.6215
M204 S250
G1 X99.79 Y99.79 F42000
; FEATURE: Outer wall
; LINE_WIDTH: 0.42
G1 F3673
M204 S5000
G1 X80.21 Y99.79 E.60164
G1 X80.21 Y80.21 E.60164
G1 X99.79 Y80.21 E.60164
G1 X99.79 Y99.73 E.5998
; WIPE_START
G1 F12000
M204 S6000
G1 X97.79 Y99.736 E-.76
; WIPE_END
G1 E-.04 F1800
M204 S10000
G17
G3 Z13 I1.217 J0 P1  F42000
;===================== date: 20250206 =====================

; don't support timelapse gcode in spiral_mode and by object sequence for I3 structure printer
; SKIPPABLE_START
; SKIPTYPE: timelapse
M622.1 S1 ; for prev firmware, default turned on
M1002 judge_flag timelapse_record_flag
M622 J1
G92 E0
G1 Z13
G1 X0 Y90 F18000 ; move to safe pos
G1 X-13.0 F3000 ; move to safe pos
M400
M1004 S5 P1  ; external shutter
M400 P300
M971 S11 C11 O0
G92 E0
G1 X0 F18000
M623

; SKIPTYPE: head_wrap_detect
M622.1 S1
M1002 judge_flag g39_3rd_layer_detect_flag
M622 J1
    ; enable nozzle clog detect at 3rd layer
    


    M622.1 S1
    M1002 judge_flag g39_detection_flag
    M622 J1
      
        M622.1 S0
        M1002 judge_flag g39_mass_exceed_flag
        M622 J1
        
            G392 S0
            M400
            G90
            M83
            M204 S5000
            G0 Z13 F4000
            G39.3 S1
            G0 Z13 F4000
            G392 S0
          
        M623
    
    M623
M623
; SKIPPABLE_END




G1 X80.95 Y85.326 F42000
G1 Z12.6
G1 E.8 F1800
; FEATURE: Sparse infill
; LINE_WIDTH: 0.45
G1 F3673
M204 S6000
G1 X80.95 Y83.698 E.05401
G1 X83.698 Y80.95 E.12889
G1 X80.95 Y80.95 E.09114
G1 X99.05 Y99.05 E.84908
G1 X99.05 Y96.302 E.09114
G1 X96.302 Y99.05 E.12889
G1 X91.374 Y99.05 E.16349
G1 X80.95 Y88.626 E.48898
G1 X80.95 Y91.374 E.09114
G1 X91.374 Y80.95 E.48898
M73 P71 R5
G1 X88.626 Y80.95 E.09114
G1 X99.05 Y91.374 E.48898
G1 X99.05 Y88.626 E.09114
G1 X88.626 Y99.05 E.48898
G1 X83.698 Y99.05 E.16349
G1 X80.95 Y96.302 E.12889
G1 X80.95 Y99.05 E.09114
G1 X99.05 Y80.95 E.84908
G1 X96.302 Y80.95 E.09114
G1 X99.05 Y83.698 E.12889
G1 X99.05 Y85.326 E.05401
; CHANGE_LAYER
; Z_HEIGHT: 12.8
; LAYER_HEIGHT: 0.2
; WIPE_START
G1 F15476.087
G1 X99.05 Y83.698 E-.61876
G1 X98.787 Y83.435 E-.14124
; WIPE_END
G1 E-.04 F1800
; layer num/total_layer_count: 64/100
; update layer progress
M73 L64
M991 S0 P63 ;notify layer change
; OBJECT_ID: 15
M204 S10000
G17
G3 Z13 I-1.216 J.047 P1  F42000
G1 X99.398 Y99.398 Z13
G1 Z12.8
G1 E.8 F1800
; FEATURE: Inner wall
G1 F3683
M204 S6000
G1 X80.602 Y99.398 E.62349
G1 X80.602 Y80.602 E.62349
G1 X99.398 Y80.602 E.62349
G1 X99.398 Y99.338 E.6215
M204 S250
G1 X99.79 Y99.79 F42000
; FEATURE: Outer wall
; LINE_WIDTH: 0.42
G1 F3683
M204 S5000
G1 X80.21 Y99.79 E.60164
G1 X80.21 Y80.21 E.60164
G1 X99.79 Y80.21 E.60164
G1 X99.79 Y99.73 E.5998
; WIPE_START
G1 F12000
M204 S6000
G1 X97.79 Y99.736 E-.76
; WIPE_END
G1 E-.04 F1800
M204 S10000
G17
G3 Z13.2 I1.217 J0 P1  F42000
;===================== date: 20250206 =====================

; don't support timelapse gcode in spiral_mode and by object sequence for I3 structure printer
; SKIPPABLE_START
; SKIPTYPE: timelapse
M622.1 S1 ; for prev firmware, default turned on
M1002 judge_flag timelapse_record_flag
M622 J1
G92 E0
G1 Z13.2
G1 X0 Y90 F18000 ; move to safe pos
G1 X-13.0 F3000 ; move to safe pos
M400
M1004 S5 P1  ; external shutter
M400 P300
M971 S11 C11 O0
G92 E0
G1 X0 F18000
M623

; SKIPTYPE: head_wrap_detect
M622.1 S1
M1002 judge_flag g39_3rd_layer_detect_flag
M622 J1
    ; enable nozzle clog detect at 3rd layer
    


    M622.1 S1
    M1002 judge_flag g39_detection_flag
    M622 J1
      
        M622.1 S0
        M1002 judge_flag g39_mass_exceed_flag
        M622 J1
        
            G392 S0
            M400
            G90
            M83
            M204 S5000
            G0 Z13.2 F4000
            G39.3 S1
            G0 Z13.2 F4000
            G392 S0
          
        M623
    
    M623
M623
; SKIPPABLE_END




G1 X99.05 Y85.326 F42000
G1 Z12.8
G1 E.8 F1800
; FEATURE: Sparse infill
; LINE_WIDTH: 0.45
G1 F3683
M204 S6000
G1 X99.05 Y83.698 E.05401
G1 X96.302 Y80.95 E.12889
G1 X99.05 Y80.95 E.09114
G1 X80.95 Y99.05 E.84908
G1 X80.95 Y96.302 E.09114
G1 X83.698 Y99.05 E.12889
G1 X88.626 Y99.05 E.16349
G1 X99.05 Y88.626 E.48898
G1 X99.05 Y91.374 E.09114
G1 X88.626 Y80.95 E.48898
G1 X91.374 Y80.95 E.09114
G1 X80.95 Y91.374 E.48898
G1 X80.95 Y88.626 E.09114
G1 X91.374 Y99.05 E.48898
G1 X96.302 Y99.05 E.16349
G1 X99.05 Y96.302 E.12889
G1 X99.05 Y99.05 E.09114
G1 X80.95 Y80.95 E.84908
G1 X83.698 Y80.95 E.09114
G1 X80.95 Y83.698 E.12889
G1 X80.95 Y85.326 E.05401
; CHANGE_LAYER
; Z_HEIGHT: 13
; LAYER_HEIGHT: 0.2
; WIPE_START
G1 F15476.087
G1 X80.95 Y83.698 E-.61876
G1 X81.213 Y83.435 E-.14124
; WIPE_END
G1 E-.04 F1800
; layer num/total_layer_count: 65/100
; update layer progress
M73 L65
M991 S0 P64 ;notify layer change
; OBJECT_ID: 15
M204 S10000
G17
G3 Z13.2 I-.803 J.915 P1  F42000
G1 X99.398 Y99.398 Z13.2
G1 Z13
G1 E.8 F1800
; FEATURE: Inner wall
G1 F3673
M204 S6000
G1 X80.602 Y99.398 E.62349
G1 X80.602 Y80.602 E.62349
G1 X99.398 Y80.602 E.62349
G1 X99.398 Y99.338 E.6215
M204 S250
G1 X99.79 Y99.79 F42000
; FEATURE: Outer wall
; LINE_WIDTH: 0.42
G1 F3673
M204 S5000
G1 X80.21 Y99.79 E.60164
G1 X80.21 Y80.21 E.60164
G1 X99.79 Y80.21 E.60164
G1 X99.79 Y99.73 E.5998
; WIPE_START
G1 F12000
M204 S6000
G1 X97.79 Y99.736 E-.76
; WIPE_END
G1 E-.04 F1800
M204 S10000
G17
G3 Z13.4 I1.217 J0 P1  F42000
;===================== date: 20250206 =====================

; don't support timelapse gcode in spiral_mode and by object sequence for I3 structure printer
; SKIPPABLE_START
; SKIPTYPE: timelapse
M622.1 S1 ; for prev firmware, default turned on
M1002 judge_flag timelapse_record_flag
M622 J1
G92 E0
G1 Z13.4
M73 P72 R5
G1 X0 Y90 F18000 ; move to safe pos
G1 X-13.0 F3000 ; move to safe pos
M400
M1004 S5 P1  ; external shutter
M400 P300
M971 S11 C11 O0
G92 E0
G1 X0 F18000
M623

; SKIPTYPE: head_wrap_detect
M622.1 S1
M1002 judge_flag g39_3rd_layer_detect_flag
M622 J1
    ; enable nozzle clog detect at 3rd layer
    


    M622.1 S1
    M1002 judge_flag g39_detection_flag
    M622 J1
      
        M622.1 S0
        M1002 judge_flag g39_mass_exceed_flag
        M622 J1
        
            G392 S0
            M400
            G90
            M83
            M204 S5000
            G0 Z13.4 F4000
            G39.3 S1
            G0 Z13.4 F4000
            G392 S0
          
        M623
    
    M623
M623
; SKIPPABLE_END




G1 X80.95 Y85.326 F42000
G1 Z13
G1 E.8 F1800
; FEATURE: Sparse infill
; LINE_WIDTH: 0.45
G1 F3673
M204 S6000
G1 X80.95 Y83.698 E.05401
G1 X83.698 Y80.95 E.12889
G1 X80.95 Y80.95 E.09114
G1 X99.05 Y99.05 E.84908
G1 X99.05 Y96.302 E.09114
G1 X96.302 Y99.05 E.12889
G1 X91.374 Y99.05 E.16349
G1 X80.95 Y88.626 E.48898
G1 X80.95 Y91.374 E.09114
G1 X91.374 Y80.95 E.48898
G1 X88.626 Y80.95 E.09114
G1 X99.05 Y91.374 E.48898
G1 X99.05 Y88.626 E.09114
G1 X88.626 Y99.05 E.48898
G1 X83.698 Y99.05 E.16349
G1 X80.95 Y96.302 E.12889
G1 X80.95 Y99.05 E.09114
G1 X99.05 Y80.95 E.84908
G1 X96.302 Y80.95 E.09114
G1 X99.05 Y83.698 E.12889
G1 X99.05 Y85.326 E.05401
; CHANGE_LAYER
; Z_HEIGHT: 13.2
; LAYER_HEIGHT: 0.2
; WIPE_START
G1 F15476.087
G1 X99.05 Y83.698 E-.61876
G1 X98.787 Y83.435 E-.14124
; WIPE_END
G1 E-.04 F1800
; layer num/total_layer_count: 66/100
; update layer progress
M73 L66
M991 S0 P65 ;notify layer change
; OBJECT_ID: 15
M204 S10000
G17
G3 Z13.4 I-1.216 J.047 P1  F42000
G1 X99.398 Y99.398 Z13.4
G1 Z13.2
G1 E.8 F1800
; FEATURE: Inner wall
G1 F3683
M204 S6000
G1 X80.602 Y99.398 E.62349
G1 X80.602 Y80.602 E.62349
G1 X99.398 Y80.602 E.62349
G1 X99.398 Y99.338 E.6215
M204 S250
G1 X99.79 Y99.79 F42000
; FEATURE: Outer wall
; LINE_WIDTH: 0.42
G1 F3683
M204 S5000
G1 X80.21 Y99.79 E.60164
G1 X80.21 Y80.21 E.60164
G1 X99.79 Y80.21 E.60164
G1 X99.79 Y99.73 E.5998
; WIPE_START
G1 F12000
M204 S6000
G1 X97.79 Y99.736 E-.76
; WIPE_END
G1 E-.04 F1800
M204 S10000
G17
G3 Z13.6 I1.217 J0 P1  F42000
;===================== date: 20250206 =====================

; don't support timelapse gcode in spiral_mode and by object sequence for I3 structure printer
; SKIPPABLE_START
; SKIPTYPE: timelapse
M622.1 S1 ; for prev firmware, default turned on
M1002 judge_flag timelapse_record_flag
M622 J1
G92 E0
G1 Z13.6
G1 X0 Y90 F18000 ; move to safe pos
G1 X-13.0 F3000 ; move to safe pos
M400
M1004 S5 P1  ; external shutter
M400 P300
M971 S11 C11 O0
G92 E0
G1 X0 F18000
M623

; SKIPTYPE: head_wrap_detect
M622.1 S1
M1002 judge_flag g39_3rd_layer_detect_flag
M622 J1
    ; enable nozzle clog detect at 3rd layer
    


    M622.1 S1
    M1002 judge_flag g39_detection_flag
    M622 J1
      
        M622.1 S0
        M1002 judge_flag g39_mass_exceed_flag
        M622 J1
        
            G392 S0
            M400
            G90
            M83
            M204 S5000
            G0 Z13.6 F4000
            G39.3 S1
            G0 Z13.6 F4000
            G392 S0
          
        M623
    
    M623
M623
; SKIPPABLE_END




G1 X99.05 Y85.326 F42000
G1 Z13.2
G1 E.8 F1800
; FEATURE: Sparse infill
; LINE_WIDTH: 0.45
G1 F3683
M204 S6000
G1 X99.05 Y83.698 E.05401
G1 X96.302 Y80.95 E.12889
G1 X99.05 Y80.95 E.09114
G1 X80.95 Y99.05 E.84908
G1 X80.95 Y96.302 E.09114
G1 X83.698 Y99.05 E.12889
G1 X88.626 Y99.05 E.16349
G1 X99.05 Y88.626 E.48898
G1 X99.05 Y91.374 E.09114
G1 X88.626 Y80.95 E.48898
G1 X91.374 Y80.95 E.09114
G1 X80.95 Y91.374 E.48898
G1 X80.95 Y88.626 E.09114
G1 X91.374 Y99.05 E.48898
G1 X96.302 Y99.05 E.16349
G1 X99.05 Y96.302 E.12889
G1 X99.05 Y99.05 E.09114
G1 X80.95 Y80.95 E.84908
G1 X83.698 Y80.95 E.09114
G1 X80.95 Y83.698 E.12889
G1 X80.95 Y85.326 E.05401
; CHANGE_LAYER
; Z_HEIGHT: 13.4
; LAYER_HEIGHT: 0.2
; WIPE_START
G1 F15476.087
G1 X80.95 Y83.698 E-.61876
G1 X81.213 Y83.435 E-.14124
; WIPE_END
G1 E-.04 F1800
; layer num/total_layer_count: 67/100
; update layer progress
M73 L67
M991 S0 P66 ;notify layer change
; OBJECT_ID: 15
M204 S10000
G17
G3 Z13.6 I-.803 J.915 P1  F42000
G1 X99.398 Y99.398 Z13.6
G1 Z13.4
G1 E.8 F1800
; FEATURE: Inner wall
G1 F3673
M204 S6000
G1 X80.602 Y99.398 E.62349
G1 X80.602 Y80.602 E.62349
M73 P73 R5
G1 X99.398 Y80.602 E.62349
G1 X99.398 Y99.338 E.6215
M204 S250
G1 X99.79 Y99.79 F42000
; FEATURE: Outer wall
; LINE_WIDTH: 0.42
G1 F3673
M204 S5000
G1 X80.21 Y99.79 E.60164
G1 X80.21 Y80.21 E.60164
G1 X99.79 Y80.21 E.60164
G1 X99.79 Y99.73 E.5998
; WIPE_START
G1 F12000
M204 S6000
G1 X97.79 Y99.736 E-.76
; WIPE_END
G1 E-.04 F1800
M204 S10000
G17
G3 Z13.8 I1.217 J0 P1  F42000
;===================== date: 20250206 =====================

; don't support timelapse gcode in spiral_mode and by object sequence for I3 structure printer
; SKIPPABLE_START
; SKIPTYPE: timelapse
M622.1 S1 ; for prev firmware, default turned on
M1002 judge_flag timelapse_record_flag
M622 J1
G92 E0
G1 Z13.8
G1 X0 Y90 F18000 ; move to safe pos
G1 X-13.0 F3000 ; move to safe pos
M400
M1004 S5 P1  ; external shutter
M400 P300
M971 S11 C11 O0
G92 E0
G1 X0 F18000
M623

; SKIPTYPE: head_wrap_detect
M622.1 S1
M1002 judge_flag g39_3rd_layer_detect_flag
M622 J1
    ; enable nozzle clog detect at 3rd layer
    


    M622.1 S1
    M1002 judge_flag g39_detection_flag
    M622 J1
      
        M622.1 S0
        M1002 judge_flag g39_mass_exceed_flag
        M622 J1
        
            G392 S0
            M400
            G90
            M83
            M204 S5000
            G0 Z13.8 F4000
            G39.3 S1
            G0 Z13.8 F4000
            G392 S0
          
        M623
    
    M623
M623
; SKIPPABLE_END




G1 X80.95 Y85.326 F42000
G1 Z13.4
G1 E.8 F1800
; FEATURE: Sparse infill
; LINE_WIDTH: 0.45
G1 F3673
M204 S6000
G1 X80.95 Y83.698 E.05401
G1 X83.698 Y80.95 E.12889
G1 X80.95 Y80.95 E.09114
G1 X99.05 Y99.05 E.84908
G1 X99.05 Y96.302 E.09114
G1 X96.302 Y99.05 E.12889
G1 X91.374 Y99.05 E.16349
G1 X80.95 Y88.626 E.48898
G1 X80.95 Y91.374 E.09114
G1 X91.374 Y80.95 E.48898
G1 X88.626 Y80.95 E.09114
G1 X99.05 Y91.374 E.48898
G1 X99.05 Y88.626 E.09114
G1 X88.626 Y99.05 E.48898
G1 X83.698 Y99.05 E.16349
G1 X80.95 Y96.302 E.12889
G1 X80.95 Y99.05 E.09114
G1 X99.05 Y80.95 E.84908
M73 P73 R4
G1 X96.302 Y80.95 E.09114
G1 X99.05 Y83.698 E.12889
G1 X99.05 Y85.326 E.05401
; CHANGE_LAYER
; Z_HEIGHT: 13.6
; LAYER_HEIGHT: 0.200001
; WIPE_START
G1 F15476.087
G1 X99.05 Y83.698 E-.61876
G1 X98.787 Y83.435 E-.14124
; WIPE_END
G1 E-.04 F1800
; layer num/total_layer_count: 68/100
; update layer progress
M73 L68
M991 S0 P67 ;notify layer change
; OBJECT_ID: 15
M204 S10000
G17
G3 Z13.8 I-1.216 J.047 P1  F42000
G1 X99.398 Y99.398 Z13.8
G1 Z13.6
G1 E.8 F1800
; FEATURE: Inner wall
G1 F3683
M204 S6000
G1 X80.602 Y99.398 E.62349
G1 X80.602 Y80.602 E.62349
G1 X99.398 Y80.602 E.62349
G1 X99.398 Y99.338 E.6215
M204 S250
G1 X99.79 Y99.79 F42000
; FEATURE: Outer wall
; LINE_WIDTH: 0.42
G1 F3683
M204 S5000
G1 X80.21 Y99.79 E.60164
G1 X80.21 Y80.21 E.60164
G1 X99.79 Y80.21 E.60164
G1 X99.79 Y99.73 E.5998
; WIPE_START
G1 F12000
M204 S6000
G1 X97.79 Y99.736 E-.76
; WIPE_END
G1 E-.04 F1800
M204 S10000
G17
G3 Z14 I1.217 J0 P1  F42000
;===================== date: 20250206 =====================

; don't support timelapse gcode in spiral_mode and by object sequence for I3 structure printer
; SKIPPABLE_START
; SKIPTYPE: timelapse
M622.1 S1 ; for prev firmware, default turned on
M1002 judge_flag timelapse_record_flag
M622 J1
G92 E0
G1 Z14
G1 X0 Y90 F18000 ; move to safe pos
G1 X-13.0 F3000 ; move to safe pos
M400
M1004 S5 P1  ; external shutter
M400 P300
M971 S11 C11 O0
G92 E0
G1 X0 F18000
M623

; SKIPTYPE: head_wrap_detect
M622.1 S1
M1002 judge_flag g39_3rd_layer_detect_flag
M622 J1
    ; enable nozzle clog detect at 3rd layer
    


    M622.1 S1
    M1002 judge_flag g39_detection_flag
    M622 J1
      
        M622.1 S0
        M1002 judge_flag g39_mass_exceed_flag
        M622 J1
        
            G392 S0
            M400
            G90
            M83
            M204 S5000
            G0 Z14 F4000
            G39.3 S1
            G0 Z14 F4000
            G392 S0
          
        M623
    
    M623
M623
; SKIPPABLE_END




G1 X99.05 Y85.326 F42000
G1 Z13.6
G1 E.8 F1800
; FEATURE: Sparse infill
; LINE_WIDTH: 0.45
G1 F3683
M204 S6000
G1 X99.05 Y83.698 E.05401
G1 X96.302 Y80.95 E.12889
G1 X99.05 Y80.95 E.09114
G1 X80.95 Y99.05 E.84908
G1 X80.95 Y96.302 E.09114
G1 X83.698 Y99.05 E.12889
G1 X88.626 Y99.05 E.16349
G1 X99.05 Y88.626 E.48898
G1 X99.05 Y91.374 E.09114
G1 X88.626 Y80.95 E.48898
G1 X91.374 Y80.95 E.09114
G1 X80.95 Y91.374 E.48898
G1 X80.95 Y88.626 E.09114
M73 P74 R4
G1 X91.374 Y99.05 E.48898
G1 X96.302 Y99.05 E.16349
G1 X99.05 Y96.302 E.12889
G1 X99.05 Y99.05 E.09114
G1 X80.95 Y80.95 E.84908
G1 X83.698 Y80.95 E.09114
G1 X80.95 Y83.698 E.12889
G1 X80.95 Y85.326 E.05401
; CHANGE_LAYER
; Z_HEIGHT: 13.8
; LAYER_HEIGHT: 0.2
; WIPE_START
G1 F15476.087
G1 X80.95 Y83.698 E-.61876
G1 X81.213 Y83.435 E-.14124
; WIPE_END
G1 E-.04 F1800
; layer num/total_layer_count: 69/100
; update layer progress
M73 L69
M991 S0 P68 ;notify layer change
; OBJECT_ID: 15
M204 S10000
G17
G3 Z14 I-.803 J.915 P1  F42000
G1 X99.398 Y99.398 Z14
G1 Z13.8
G1 E.8 F1800
; FEATURE: Inner wall
G1 F3673
M204 S6000
G1 X80.602 Y99.398 E.62349
G1 X80.602 Y80.602 E.62349
G1 X99.398 Y80.602 E.62349
G1 X99.398 Y99.338 E.6215
M204 S250
G1 X99.79 Y99.79 F42000
; FEATURE: Outer wall
; LINE_WIDTH: 0.42
G1 F3673
M204 S5000
G1 X80.21 Y99.79 E.60164
G1 X80.21 Y80.21 E.60164
G1 X99.79 Y80.21 E.60164
G1 X99.79 Y99.73 E.5998
; WIPE_START
G1 F12000
M204 S6000
G1 X97.79 Y99.736 E-.76
; WIPE_END
G1 E-.04 F1800
M204 S10000
G17
G3 Z14.2 I1.217 J0 P1  F42000
;===================== date: 20250206 =====================

; don't support timelapse gcode in spiral_mode and by object sequence for I3 structure printer
; SKIPPABLE_START
; SKIPTYPE: timelapse
M622.1 S1 ; for prev firmware, default turned on
M1002 judge_flag timelapse_record_flag
M622 J1
G92 E0
G1 Z14.2
G1 X0 Y90 F18000 ; move to safe pos
G1 X-13.0 F3000 ; move to safe pos
M400
M1004 S5 P1  ; external shutter
M400 P300
M971 S11 C11 O0
G92 E0
G1 X0 F18000
M623

; SKIPTYPE: head_wrap_detect
M622.1 S1
M1002 judge_flag g39_3rd_layer_detect_flag
M622 J1
    ; enable nozzle clog detect at 3rd layer
    


    M622.1 S1
    M1002 judge_flag g39_detection_flag
    M622 J1
      
        M622.1 S0
        M1002 judge_flag g39_mass_exceed_flag
        M622 J1
        
            G392 S0
            M400
            G90
            M83
            M204 S5000
            G0 Z14.2 F4000
            G39.3 S1
            G0 Z14.2 F4000
            G392 S0
          
        M623
    
    M623
M623
; SKIPPABLE_END




G1 X80.95 Y85.326 F42000
G1 Z13.8
G1 E.8 F1800
; FEATURE: Sparse infill
; LINE_WIDTH: 0.45
G1 F3673
M204 S6000
G1 X80.95 Y83.698 E.05401
G1 X83.698 Y80.95 E.12889
G1 X80.95 Y80.95 E.09114
G1 X99.05 Y99.05 E.84908
G1 X99.05 Y96.302 E.09114
G1 X96.302 Y99.05 E.12889
G1 X91.374 Y99.05 E.16349
G1 X80.95 Y88.626 E.48898
G1 X80.95 Y91.374 E.09114
G1 X91.374 Y80.95 E.48898
G1 X88.626 Y80.95 E.09114
G1 X99.05 Y91.374 E.48898
G1 X99.05 Y88.626 E.09114
G1 X88.626 Y99.05 E.48898
G1 X83.698 Y99.05 E.16349
G1 X80.95 Y96.302 E.12889
G1 X80.95 Y99.05 E.09114
G1 X99.05 Y80.95 E.84908
G1 X96.302 Y80.95 E.09114
G1 X99.05 Y83.698 E.12889
G1 X99.05 Y85.326 E.05401
; CHANGE_LAYER
; Z_HEIGHT: 14
; LAYER_HEIGHT: 0.2
; WIPE_START
G1 F15476.087
G1 X99.05 Y83.698 E-.61876
G1 X98.787 Y83.435 E-.14124
; WIPE_END
G1 E-.04 F1800
; layer num/total_layer_count: 70/100
; update layer progress
M73 L70
M991 S0 P69 ;notify layer change
; OBJECT_ID: 15
M204 S10000
G17
G3 Z14.2 I-1.216 J.047 P1  F42000
G1 X99.398 Y99.398 Z14.2
G1 Z14
G1 E.8 F1800
; FEATURE: Inner wall
G1 F3683
M204 S6000
G1 X80.602 Y99.398 E.62349
G1 X80.602 Y80.602 E.62349
G1 X99.398 Y80.602 E.62349
G1 X99.398 Y99.338 E.6215
M204 S250
G1 X99.79 Y99.79 F42000
; FEATURE: Outer wall
; LINE_WIDTH: 0.42
G1 F3683
M204 S5000
G1 X80.21 Y99.79 E.60164
G1 X80.21 Y80.21 E.60164
G1 X99.79 Y80.21 E.60164
G1 X99.79 Y99.73 E.5998
; WIPE_START
G1 F12000
M204 S6000
G1 X97.79 Y99.736 E-.76
; WIPE_END
G1 E-.04 F1800
M204 S10000
G17
G3 Z14.4 I1.217 J0 P1  F42000
;===================== date: 20250206 =====================

; don't support timelapse gcode in spiral_mode and by object sequence for I3 structure printer
; SKIPPABLE_START
; SKIPTYPE: timelapse
M622.1 S1 ; for prev firmware, default turned on
M1002 judge_flag timelapse_record_flag
M622 J1
G92 E0
G1 Z14.4
G1 X0 Y90 F18000 ; move to safe pos
M73 P75 R4
G1 X-13.0 F3000 ; move to safe pos
M400
M1004 S5 P1  ; external shutter
M400 P300
M971 S11 C11 O0
G92 E0
G1 X0 F18000
M623

; SKIPTYPE: head_wrap_detect
M622.1 S1
M1002 judge_flag g39_3rd_layer_detect_flag
M622 J1
    ; enable nozzle clog detect at 3rd layer
    


    M622.1 S1
    M1002 judge_flag g39_detection_flag
    M622 J1
      
        M622.1 S0
        M1002 judge_flag g39_mass_exceed_flag
        M622 J1
        
            G392 S0
            M400
            G90
            M83
            M204 S5000
            G0 Z14.4 F4000
            G39.3 S1
            G0 Z14.4 F4000
            G392 S0
          
        M623
    
    M623
M623
; SKIPPABLE_END




G1 X99.05 Y85.326 F42000
G1 Z14
G1 E.8 F1800
; FEATURE: Sparse infill
; LINE_WIDTH: 0.45
G1 F3683
M204 S6000
G1 X99.05 Y83.698 E.05401
G1 X96.302 Y80.95 E.12889
G1 X99.05 Y80.95 E.09114
G1 X80.95 Y99.05 E.84908
G1 X80.95 Y96.302 E.09114
G1 X83.698 Y99.05 E.12889
G1 X88.626 Y99.05 E.16349
G1 X99.05 Y88.626 E.48898
G1 X99.05 Y91.374 E.09114
G1 X88.626 Y80.95 E.48898
G1 X91.374 Y80.95 E.09114
G1 X80.95 Y91.374 E.48898
G1 X80.95 Y88.626 E.09114
G1 X91.374 Y99.05 E.48898
G1 X96.302 Y99.05 E.16349
G1 X99.05 Y96.302 E.12889
G1 X99.05 Y99.05 E.09114
G1 X80.95 Y80.95 E.84908
G1 X83.698 Y80.95 E.09114
G1 X80.95 Y83.698 E.12889
G1 X80.95 Y85.326 E.05401
; CHANGE_LAYER
; Z_HEIGHT: 14.2
; LAYER_HEIGHT: 0.2
; WIPE_START
G1 F15476.087
G1 X80.95 Y83.698 E-.61876
G1 X81.213 Y83.435 E-.14124
; WIPE_END
G1 E-.04 F1800
; layer num/total_layer_count: 71/100
; update layer progress
M73 L71
M991 S0 P70 ;notify layer change
; OBJECT_ID: 15
M204 S10000
G17
G3 Z14.4 I-.803 J.915 P1  F42000
G1 X99.398 Y99.398 Z14.4
G1 Z14.2
G1 E.8 F1800
; FEATURE: Inner wall
G1 F3673
M204 S6000
G1 X80.602 Y99.398 E.62349
G1 X80.602 Y80.602 E.62349
G1 X99.398 Y80.602 E.62349
G1 X99.398 Y99.338 E.6215
M204 S250
G1 X99.79 Y99.79 F42000
; FEATURE: Outer wall
; LINE_WIDTH: 0.42
G1 F3673
M204 S5000
G1 X80.21 Y99.79 E.60164
G1 X80.21 Y80.21 E.60164
G1 X99.79 Y80.21 E.60164
G1 X99.79 Y99.73 E.5998
; WIPE_START
G1 F12000
M204 S6000
G1 X97.79 Y99.736 E-.76
; WIPE_END
G1 E-.04 F1800
M204 S10000
G17
G3 Z14.6 I1.217 J0 P1  F42000
;===================== date: 20250206 =====================

; don't support timelapse gcode in spiral_mode and by object sequence for I3 structure printer
; SKIPPABLE_START
; SKIPTYPE: timelapse
M622.1 S1 ; for prev firmware, default turned on
M1002 judge_flag timelapse_record_flag
M622 J1
G92 E0
G1 Z14.6
G1 X0 Y90 F18000 ; move to safe pos
G1 X-13.0 F3000 ; move to safe pos
M400
M1004 S5 P1  ; external shutter
M400 P300
M971 S11 C11 O0
G92 E0
G1 X0 F18000
M623

; SKIPTYPE: head_wrap_detect
M622.1 S1
M1002 judge_flag g39_3rd_layer_detect_flag
M622 J1
    ; enable nozzle clog detect at 3rd layer
    


    M622.1 S1
    M1002 judge_flag g39_detection_flag
    M622 J1
      
        M622.1 S0
        M1002 judge_flag g39_mass_exceed_flag
        M622 J1
        
            G392 S0
            M400
            G90
            M83
            M204 S5000
            G0 Z14.6 F4000
            G39.3 S1
            G0 Z14.6 F4000
            G392 S0
          
        M623
    
    M623
M623
; SKIPPABLE_END




G1 X80.95 Y85.326 F42000
G1 Z14.2
G1 E.8 F1800
; FEATURE: Sparse infill
; LINE_WIDTH: 0.45
G1 F3673
M204 S6000
G1 X80.95 Y83.698 E.05401
G1 X83.698 Y80.95 E.12889
G1 X80.95 Y80.95 E.09114
G1 X99.05 Y99.05 E.84908
G1 X99.05 Y96.302 E.09114
G1 X96.302 Y99.05 E.12889
G1 X91.374 Y99.05 E.16349
G1 X80.95 Y88.626 E.48898
G1 X80.95 Y91.374 E.09114
G1 X91.374 Y80.95 E.48898
G1 X88.626 Y80.95 E.09114
G1 X99.05 Y91.374 E.48898
G1 X99.05 Y88.626 E.09114
G1 X88.626 Y99.05 E.48898
G1 X83.698 Y99.05 E.16349
G1 X80.95 Y96.302 E.12889
G1 X80.95 Y99.05 E.09114
G1 X99.05 Y80.95 E.84908
G1 X96.302 Y80.95 E.09114
G1 X99.05 Y83.698 E.12889
G1 X99.05 Y85.326 E.05401
; CHANGE_LAYER
; Z_HEIGHT: 14.4
; LAYER_HEIGHT: 0.2
; WIPE_START
G1 F15476.087
G1 X99.05 Y83.698 E-.61876
G1 X98.787 Y83.435 E-.14124
; WIPE_END
G1 E-.04 F1800
; layer num/total_layer_count: 72/100
; update layer progress
M73 L72
M991 S0 P71 ;notify layer change
; OBJECT_ID: 15
M204 S10000
G17
G3 Z14.6 I-1.216 J.047 P1  F42000
G1 X99.398 Y99.398 Z14.6
G1 Z14.4
G1 E.8 F1800
; FEATURE: Inner wall
G1 F3683
M204 S6000
G1 X80.602 Y99.398 E.62349
G1 X80.602 Y80.602 E.62349
G1 X99.398 Y80.602 E.62349
G1 X99.398 Y99.338 E.6215
M204 S250
G1 X99.79 Y99.79 F42000
; FEATURE: Outer wall
; LINE_WIDTH: 0.42
M73 P76 R4
G1 F3683
M204 S5000
G1 X80.21 Y99.79 E.60164
G1 X80.21 Y80.21 E.60164
G1 X99.79 Y80.21 E.60164
G1 X99.79 Y99.73 E.5998
; WIPE_START
G1 F12000
M204 S6000
G1 X97.79 Y99.736 E-.76
; WIPE_END
G1 E-.04 F1800
M204 S10000
G17
G3 Z14.8 I1.217 J0 P1  F42000
;===================== date: 20250206 =====================

; don't support timelapse gcode in spiral_mode and by object sequence for I3 structure printer
; SKIPPABLE_START
; SKIPTYPE: timelapse
M622.1 S1 ; for prev firmware, default turned on
M1002 judge_flag timelapse_record_flag
M622 J1
G92 E0
G1 Z14.8
G1 X0 Y90 F18000 ; move to safe pos
G1 X-13.0 F3000 ; move to safe pos
M400
M1004 S5 P1  ; external shutter
M400 P300
M971 S11 C11 O0
G92 E0
G1 X0 F18000
M623

; SKIPTYPE: head_wrap_detect
M622.1 S1
M1002 judge_flag g39_3rd_layer_detect_flag
M622 J1
    ; enable nozzle clog detect at 3rd layer
    


    M622.1 S1
    M1002 judge_flag g39_detection_flag
    M622 J1
      
        M622.1 S0
        M1002 judge_flag g39_mass_exceed_flag
        M622 J1
        
            G392 S0
            M400
            G90
            M83
            M204 S5000
            G0 Z14.8 F4000
            G39.3 S1
            G0 Z14.8 F4000
            G392 S0
          
        M623
    
    M623
M623
; SKIPPABLE_END




G1 X99.05 Y85.326 F42000
G1 Z14.4
G1 E.8 F1800
; FEATURE: Sparse infill
; LINE_WIDTH: 0.45
G1 F3683
M204 S6000
G1 X99.05 Y83.698 E.05401
G1 X96.302 Y80.95 E.12889
G1 X99.05 Y80.95 E.09114
G1 X80.95 Y99.05 E.84908
G1 X80.95 Y96.302 E.09114
G1 X83.698 Y99.05 E.12889
G1 X88.626 Y99.05 E.16349
G1 X99.05 Y88.626 E.48898
G1 X99.05 Y91.374 E.09114
G1 X88.626 Y80.95 E.48898
G1 X91.374 Y80.95 E.09114
G1 X80.95 Y91.374 E.48898
G1 X80.95 Y88.626 E.09114
G1 X91.374 Y99.05 E.48898
G1 X96.302 Y99.05 E.16349
G1 X99.05 Y96.302 E.12889
G1 X99.05 Y99.05 E.09114
G1 X80.95 Y80.95 E.84908
G1 X83.698 Y80.95 E.09114
G1 X80.95 Y83.698 E.12889
G1 X80.95 Y85.326 E.05401
; CHANGE_LAYER
; Z_HEIGHT: 14.6
; LAYER_HEIGHT: 0.200001
; WIPE_START
G1 F15476.087
G1 X80.95 Y83.698 E-.61876
G1 X81.213 Y83.435 E-.14124
; WIPE_END
G1 E-.04 F1800
; layer num/total_layer_count: 73/100
; update layer progress
M73 L73
M991 S0 P72 ;notify layer change
; OBJECT_ID: 15
M204 S10000
G17
G3 Z14.8 I-.803 J.915 P1  F42000
G1 X99.398 Y99.398 Z14.8
G1 Z14.6
G1 E.8 F1800
; FEATURE: Inner wall
G1 F3673
M204 S6000
G1 X80.602 Y99.398 E.62349
G1 X80.602 Y80.602 E.62349
G1 X99.398 Y80.602 E.62349
G1 X99.398 Y99.338 E.6215
M204 S250
G1 X99.79 Y99.79 F42000
; FEATURE: Outer wall
; LINE_WIDTH: 0.42
G1 F3673
M204 S5000
G1 X80.21 Y99.79 E.60164
G1 X80.21 Y80.21 E.60164
G1 X99.79 Y80.21 E.60164
G1 X99.79 Y99.73 E.5998
; WIPE_START
G1 F12000
M204 S6000
G1 X97.79 Y99.736 E-.76
; WIPE_END
G1 E-.04 F1800
M204 S10000
G17
G3 Z15 I1.217 J0 P1  F42000
;===================== date: 20250206 =====================

; don't support timelapse gcode in spiral_mode and by object sequence for I3 structure printer
; SKIPPABLE_START
; SKIPTYPE: timelapse
M622.1 S1 ; for prev firmware, default turned on
M1002 judge_flag timelapse_record_flag
M622 J1
G92 E0
G1 Z15
G1 X0 Y90 F18000 ; move to safe pos
G1 X-13.0 F3000 ; move to safe pos
M400
M1004 S5 P1  ; external shutter
M400 P300
M971 S11 C11 O0
G92 E0
G1 X0 F18000
M623

; SKIPTYPE: head_wrap_detect
M622.1 S1
M1002 judge_flag g39_3rd_layer_detect_flag
M622 J1
    ; enable nozzle clog detect at 3rd layer
    


    M622.1 S1
    M1002 judge_flag g39_detection_flag
    M622 J1
      
        M622.1 S0
        M1002 judge_flag g39_mass_exceed_flag
        M622 J1
        
            G392 S0
            M400
            G90
            M83
            M204 S5000
            G0 Z15 F4000
            G39.3 S1
            G0 Z15 F4000
            G392 S0
          
        M623
    
    M623
M623
; SKIPPABLE_END




G1 X80.95 Y85.326 F42000
G1 Z14.6
G1 E.8 F1800
; FEATURE: Sparse infill
; LINE_WIDTH: 0.45
G1 F3673
M204 S6000
G1 X80.95 Y83.698 E.05401
G1 X83.698 Y80.95 E.12889
G1 X80.95 Y80.95 E.09114
G1 X99.05 Y99.05 E.84908
G1 X99.05 Y96.302 E.09114
G1 X96.302 Y99.05 E.12889
G1 X91.374 Y99.05 E.16349
G1 X80.95 Y88.626 E.48898
G1 X80.95 Y91.374 E.09114
G1 X91.374 Y80.95 E.48898
G1 X88.626 Y80.95 E.09114
G1 X99.05 Y91.374 E.48898
G1 X99.05 Y88.626 E.09114
G1 X88.626 Y99.05 E.48898
G1 X83.698 Y99.05 E.16349
M73 P77 R4
G1 X80.95 Y96.302 E.12889
G1 X80.95 Y99.05 E.09114
G1 X99.05 Y80.95 E.84908
G1 X96.302 Y80.95 E.09114
G1 X99.05 Y83.698 E.12889
G1 X99.05 Y85.326 E.05401
; CHANGE_LAYER
; Z_HEIGHT: 14.8
; LAYER_HEIGHT: 0.2
; WIPE_START
G1 F15476.087
G1 X99.05 Y83.698 E-.61876
G1 X98.787 Y83.435 E-.14124
; WIPE_END
G1 E-.04 F1800
; layer num/total_layer_count: 74/100
; update layer progress
M73 L74
M991 S0 P73 ;notify layer change
; OBJECT_ID: 15
M204 S10000
G17
G3 Z15 I-1.216 J.047 P1  F42000
G1 X99.398 Y99.398 Z15
G1 Z14.8
G1 E.8 F1800
; FEATURE: Inner wall
G1 F3683
M204 S6000
G1 X80.602 Y99.398 E.62349
G1 X80.602 Y80.602 E.62349
G1 X99.398 Y80.602 E.62349
G1 X99.398 Y99.338 E.6215
M204 S250
G1 X99.79 Y99.79 F42000
; FEATURE: Outer wall
; LINE_WIDTH: 0.42
G1 F3683
M204 S5000
G1 X80.21 Y99.79 E.60164
G1 X80.21 Y80.21 E.60164
G1 X99.79 Y80.21 E.60164
G1 X99.79 Y99.73 E.5998
; WIPE_START
G1 F12000
M204 S6000
G1 X97.79 Y99.736 E-.76
; WIPE_END
G1 E-.04 F1800
M204 S10000
G17
G3 Z15.2 I1.217 J0 P1  F42000
;===================== date: 20250206 =====================

; don't support timelapse gcode in spiral_mode and by object sequence for I3 structure printer
; SKIPPABLE_START
; SKIPTYPE: timelapse
M622.1 S1 ; for prev firmware, default turned on
M1002 judge_flag timelapse_record_flag
M622 J1
G92 E0
G1 Z15.2
G1 X0 Y90 F18000 ; move to safe pos
G1 X-13.0 F3000 ; move to safe pos
M400
M1004 S5 P1  ; external shutter
M400 P300
M971 S11 C11 O0
G92 E0
G1 X0 F18000
M623

; SKIPTYPE: head_wrap_detect
M622.1 S1
M1002 judge_flag g39_3rd_layer_detect_flag
M622 J1
    ; enable nozzle clog detect at 3rd layer
    


    M622.1 S1
    M1002 judge_flag g39_detection_flag
    M622 J1
      
        M622.1 S0
        M1002 judge_flag g39_mass_exceed_flag
        M622 J1
        
            G392 S0
            M400
            G90
            M83
            M204 S5000
            G0 Z15.2 F4000
            G39.3 S1
            G0 Z15.2 F4000
            G392 S0
          
        M623
    
    M623
M623
; SKIPPABLE_END




G1 X99.05 Y85.326 F42000
G1 Z14.8
G1 E.8 F1800
; FEATURE: Sparse infill
; LINE_WIDTH: 0.45
G1 F3683
M204 S6000
G1 X99.05 Y83.698 E.05401
G1 X96.302 Y80.95 E.12889
G1 X99.05 Y80.95 E.09114
G1 X80.95 Y99.05 E.84908
G1 X80.95 Y96.302 E.09114
G1 X83.698 Y99.05 E.12889
G1 X88.626 Y99.05 E.16349
G1 X99.05 Y88.626 E.48898
G1 X99.05 Y91.374 E.09114
G1 X88.626 Y80.95 E.48898
G1 X91.374 Y80.95 E.09114
G1 X80.95 Y91.374 E.48898
G1 X80.95 Y88.626 E.09114
G1 X91.374 Y99.05 E.48898
G1 X96.302 Y99.05 E.16349
G1 X99.05 Y96.302 E.12889
G1 X99.05 Y99.05 E.09114
G1 X80.95 Y80.95 E.84908
G1 X83.698 Y80.95 E.09114
G1 X80.95 Y83.698 E.12889
G1 X80.95 Y85.326 E.05401
; CHANGE_LAYER
; Z_HEIGHT: 15
; LAYER_HEIGHT: 0.2
; WIPE_START
G1 F15476.087
G1 X80.95 Y83.698 E-.61876
G1 X81.213 Y83.435 E-.14124
; WIPE_END
G1 E-.04 F1800
; layer num/total_layer_count: 75/100
; update layer progress
M73 L75
M991 S0 P74 ;notify layer change
; OBJECT_ID: 15
M204 S10000
G17
G3 Z15.2 I-.803 J.915 P1  F42000
G1 X99.398 Y99.398 Z15.2
G1 Z15
G1 E.8 F1800
; FEATURE: Inner wall
G1 F3673
M204 S6000
G1 X80.602 Y99.398 E.62349
G1 X80.602 Y80.602 E.62349
G1 X99.398 Y80.602 E.62349
G1 X99.398 Y99.338 E.6215
M204 S250
G1 X99.79 Y99.79 F42000
; FEATURE: Outer wall
; LINE_WIDTH: 0.42
G1 F3673
M204 S5000
G1 X80.21 Y99.79 E.60164
G1 X80.21 Y80.21 E.60164
G1 X99.79 Y80.21 E.60164
G1 X99.79 Y99.73 E.5998
; WIPE_START
G1 F12000
M204 S6000
G1 X97.79 Y99.736 E-.76
; WIPE_END
G1 E-.04 F1800
M204 S10000
G17
G3 Z15.4 I1.217 J0 P1  F42000
;===================== date: 20250206 =====================

; don't support timelapse gcode in spiral_mode and by object sequence for I3 structure printer
; SKIPPABLE_START
; SKIPTYPE: timelapse
M622.1 S1 ; for prev firmware, default turned on
M1002 judge_flag timelapse_record_flag
M622 J1
G92 E0
G1 Z15.4
G1 X0 Y90 F18000 ; move to safe pos
G1 X-13.0 F3000 ; move to safe pos
M400
M1004 S5 P1  ; external shutter
M400 P300
M971 S11 C11 O0
G92 E0
G1 X0 F18000
M623

; SKIPTYPE: head_wrap_detect
M622.1 S1
M1002 judge_flag g39_3rd_layer_detect_flag
M622 J1
    ; enable nozzle clog detect at 3rd layer
    


    M622.1 S1
    M1002 judge_flag g39_detection_flag
    M622 J1
      
        M622.1 S0
        M1002 judge_flag g39_mass_exceed_flag
        M622 J1
        
            G392 S0
            M400
            G90
            M83
            M204 S5000
            G0 Z15.4 F4000
            G39.3 S1
            G0 Z15.4 F4000
            G392 S0
          
        M623
    
    M623
M623
; SKIPPABLE_END




G1 X80.95 Y85.326 F42000
G1 Z15
G1 E.8 F1800
; FEATURE: Sparse infill
; LINE_WIDTH: 0.45
M73 P78 R4
G1 F3673
M204 S6000
G1 X80.95 Y83.698 E.05401
G1 X83.698 Y80.95 E.12889
G1 X80.95 Y80.95 E.09114
G1 X99.05 Y99.05 E.84908
G1 X99.05 Y96.302 E.09114
G1 X96.302 Y99.05 E.12889
G1 X91.374 Y99.05 E.16349
G1 X80.95 Y88.626 E.48898
G1 X80.95 Y91.374 E.09114
G1 X91.374 Y80.95 E.48898
G1 X88.626 Y80.95 E.09114
G1 X99.05 Y91.374 E.48898
G1 X99.05 Y88.626 E.09114
G1 X88.626 Y99.05 E.48898
G1 X83.698 Y99.05 E.16349
G1 X80.95 Y96.302 E.12889
G1 X80.95 Y99.05 E.09114
G1 X99.05 Y80.95 E.84908
G1 X96.302 Y80.95 E.09114
G1 X99.05 Y83.698 E.12889
G1 X99.05 Y85.326 E.05401
; CHANGE_LAYER
; Z_HEIGHT: 15.2
; LAYER_HEIGHT: 0.2
; WIPE_START
G1 F15476.087
G1 X99.05 Y83.698 E-.61876
G1 X98.787 Y83.435 E-.14124
; WIPE_END
G1 E-.04 F1800
; layer num/total_layer_count: 76/100
; update layer progress
M73 L76
M991 S0 P75 ;notify layer change
; OBJECT_ID: 15
M204 S10000
G17
G3 Z15.4 I-1.216 J.047 P1  F42000
G1 X99.398 Y99.398 Z15.4
G1 Z15.2
G1 E.8 F1800
; FEATURE: Inner wall
G1 F3683
M204 S6000
G1 X80.602 Y99.398 E.62349
G1 X80.602 Y80.602 E.62349
G1 X99.398 Y80.602 E.62349
G1 X99.398 Y99.338 E.6215
M204 S250
G1 X99.79 Y99.79 F42000
; FEATURE: Outer wall
; LINE_WIDTH: 0.42
G1 F3683
M204 S5000
G1 X80.21 Y99.79 E.60164
G1 X80.21 Y80.21 E.60164
G1 X99.79 Y80.21 E.60164
G1 X99.79 Y99.73 E.5998
; WIPE_START
G1 F12000
M204 S6000
G1 X97.79 Y99.736 E-.76
; WIPE_END
G1 E-.04 F1800
M204 S10000
G17
G3 Z15.6 I1.217 J0 P1  F42000
;===================== date: 20250206 =====================

; don't support timelapse gcode in spiral_mode and by object sequence for I3 structure printer
; SKIPPABLE_START
; SKIPTYPE: timelapse
M622.1 S1 ; for prev firmware, default turned on
M1002 judge_flag timelapse_record_flag
M622 J1
G92 E0
G1 Z15.6
G1 X0 Y90 F18000 ; move to safe pos
G1 X-13.0 F3000 ; move to safe pos
M400
M1004 S5 P1  ; external shutter
M400 P300
M971 S11 C11 O0
G92 E0
G1 X0 F18000
M623

; SKIPTYPE: head_wrap_detect
M622.1 S1
M1002 judge_flag g39_3rd_layer_detect_flag
M622 J1
    ; enable nozzle clog detect at 3rd layer
    


    M622.1 S1
    M1002 judge_flag g39_detection_flag
    M622 J1
      
        M622.1 S0
        M1002 judge_flag g39_mass_exceed_flag
        M622 J1
        
            G392 S0
            M400
            G90
            M83
            M204 S5000
            G0 Z15.6 F4000
            G39.3 S1
            G0 Z15.6 F4000
            G392 S0
          
        M623
    
    M623
M623
; SKIPPABLE_END




G1 X99.05 Y85.326 F42000
G1 Z15.2
G1 E.8 F1800
; FEATURE: Sparse infill
; LINE_WIDTH: 0.45
G1 F3683
M204 S6000
G1 X99.05 Y83.698 E.05401
G1 X96.302 Y80.95 E.12889
G1 X99.05 Y80.95 E.09114
G1 X80.95 Y99.05 E.84908
G1 X80.95 Y96.302 E.09114
G1 X83.698 Y99.05 E.12889
G1 X88.626 Y99.05 E.16349
G1 X99.05 Y88.626 E.48898
G1 X99.05 Y91.374 E.09114
G1 X88.626 Y80.95 E.48898
G1 X91.374 Y80.95 E.09114
M73 P78 R3
G1 X80.95 Y91.374 E.48898
G1 X80.95 Y88.626 E.09114
G1 X91.374 Y99.05 E.48898
G1 X96.302 Y99.05 E.16349
G1 X99.05 Y96.302 E.12889
G1 X99.05 Y99.05 E.09114
G1 X80.95 Y80.95 E.84908
G1 X83.698 Y80.95 E.09114
G1 X80.95 Y83.698 E.12889
G1 X80.95 Y85.326 E.05401
; CHANGE_LAYER
; Z_HEIGHT: 15.4
; LAYER_HEIGHT: 0.2
; WIPE_START
G1 F15476.087
G1 X80.95 Y83.698 E-.61876
G1 X81.213 Y83.435 E-.14124
; WIPE_END
G1 E-.04 F1800
; layer num/total_layer_count: 77/100
; update layer progress
M73 L77
M991 S0 P76 ;notify layer change
; OBJECT_ID: 15
M204 S10000
G17
G3 Z15.6 I-.803 J.915 P1  F42000
G1 X99.398 Y99.398 Z15.6
G1 Z15.4
G1 E.8 F1800
; FEATURE: Inner wall
G1 F3673
M204 S6000
G1 X80.602 Y99.398 E.62349
M73 P79 R3
G1 X80.602 Y80.602 E.62349
G1 X99.398 Y80.602 E.62349
G1 X99.398 Y99.338 E.6215
M204 S250
G1 X99.79 Y99.79 F42000
; FEATURE: Outer wall
; LINE_WIDTH: 0.42
G1 F3673
M204 S5000
G1 X80.21 Y99.79 E.60164
G1 X80.21 Y80.21 E.60164
G1 X99.79 Y80.21 E.60164
G1 X99.79 Y99.73 E.5998
; WIPE_START
G1 F12000
M204 S6000
G1 X97.79 Y99.736 E-.76
; WIPE_END
G1 E-.04 F1800
M204 S10000
G17
G3 Z15.8 I1.217 J0 P1  F42000
;===================== date: 20250206 =====================

; don't support timelapse gcode in spiral_mode and by object sequence for I3 structure printer
; SKIPPABLE_START
; SKIPTYPE: timelapse
M622.1 S1 ; for prev firmware, default turned on
M1002 judge_flag timelapse_record_flag
M622 J1
G92 E0
G1 Z15.8
G1 X0 Y90 F18000 ; move to safe pos
G1 X-13.0 F3000 ; move to safe pos
M400
M1004 S5 P1  ; external shutter
M400 P300
M971 S11 C11 O0
G92 E0
G1 X0 F18000
M623

; SKIPTYPE: head_wrap_detect
M622.1 S1
M1002 judge_flag g39_3rd_layer_detect_flag
M622 J1
    ; enable nozzle clog detect at 3rd layer
    


    M622.1 S1
    M1002 judge_flag g39_detection_flag
    M622 J1
      
        M622.1 S0
        M1002 judge_flag g39_mass_exceed_flag
        M622 J1
        
            G392 S0
            M400
            G90
            M83
            M204 S5000
            G0 Z15.8 F4000
            G39.3 S1
            G0 Z15.8 F4000
            G392 S0
          
        M623
    
    M623
M623
; SKIPPABLE_END




G1 X80.95 Y85.326 F42000
G1 Z15.4
G1 E.8 F1800
; FEATURE: Sparse infill
; LINE_WIDTH: 0.45
G1 F3673
M204 S6000
G1 X80.95 Y83.698 E.05401
G1 X83.698 Y80.95 E.12889
G1 X80.95 Y80.95 E.09114
G1 X99.05 Y99.05 E.84908
G1 X99.05 Y96.302 E.09114
G1 X96.302 Y99.05 E.12889
G1 X91.374 Y99.05 E.16349
G1 X80.95 Y88.626 E.48898
G1 X80.95 Y91.374 E.09114
G1 X91.374 Y80.95 E.48898
G1 X88.626 Y80.95 E.09114
G1 X99.05 Y91.374 E.48898
G1 X99.05 Y88.626 E.09114
G1 X88.626 Y99.05 E.48898
G1 X83.698 Y99.05 E.16349
G1 X80.95 Y96.302 E.12889
G1 X80.95 Y99.05 E.09114
G1 X99.05 Y80.95 E.84908
G1 X96.302 Y80.95 E.09114
G1 X99.05 Y83.698 E.12889
G1 X99.05 Y85.326 E.05401
; CHANGE_LAYER
; Z_HEIGHT: 15.6
; LAYER_HEIGHT: 0.200001
; WIPE_START
G1 F15476.087
G1 X99.05 Y83.698 E-.61876
G1 X98.787 Y83.435 E-.14124
; WIPE_END
G1 E-.04 F1800
; layer num/total_layer_count: 78/100
; update layer progress
M73 L78
M991 S0 P77 ;notify layer change
; OBJECT_ID: 15
M204 S10000
G17
G3 Z15.8 I-1.216 J.047 P1  F42000
G1 X99.398 Y99.398 Z15.8
G1 Z15.6
G1 E.8 F1800
; FEATURE: Inner wall
G1 F3683
M204 S6000
G1 X80.602 Y99.398 E.62349
G1 X80.602 Y80.602 E.62349
G1 X99.398 Y80.602 E.62349
G1 X99.398 Y99.338 E.6215
M204 S250
G1 X99.79 Y99.79 F42000
; FEATURE: Outer wall
; LINE_WIDTH: 0.42
G1 F3683
M204 S5000
G1 X80.21 Y99.79 E.60164
G1 X80.21 Y80.21 E.60164
G1 X99.79 Y80.21 E.60164
G1 X99.79 Y99.73 E.5998
; WIPE_START
G1 F12000
M204 S6000
G1 X97.79 Y99.736 E-.76
; WIPE_END
G1 E-.04 F1800
M204 S10000
G17
G3 Z16 I1.217 J0 P1  F42000
;===================== date: 20250206 =====================

; don't support timelapse gcode in spiral_mode and by object sequence for I3 structure printer
; SKIPPABLE_START
; SKIPTYPE: timelapse
M622.1 S1 ; for prev firmware, default turned on
M1002 judge_flag timelapse_record_flag
M622 J1
G92 E0
G1 Z16
G1 X0 Y90 F18000 ; move to safe pos
G1 X-13.0 F3000 ; move to safe pos
M400
M1004 S5 P1  ; external shutter
M400 P300
M971 S11 C11 O0
G92 E0
G1 X0 F18000
M623

; SKIPTYPE: head_wrap_detect
M622.1 S1
M1002 judge_flag g39_3rd_layer_detect_flag
M622 J1
    ; enable nozzle clog detect at 3rd layer
    


    M622.1 S1
    M1002 judge_flag g39_detection_flag
    M622 J1
      
        M622.1 S0
        M1002 judge_flag g39_mass_exceed_flag
        M622 J1
        
            G392 S0
            M400
            G90
            M83
            M204 S5000
            G0 Z16 F4000
            G39.3 S1
            G0 Z16 F4000
            G392 S0
          
        M623
    
    M623
M623
; SKIPPABLE_END




G1 X99.05 Y85.326 F42000
G1 Z15.6
G1 E.8 F1800
; FEATURE: Sparse infill
; LINE_WIDTH: 0.45
G1 F3683
M204 S6000
G1 X99.05 Y83.698 E.05401
G1 X96.302 Y80.95 E.12889
G1 X99.05 Y80.95 E.09114
G1 X80.95 Y99.05 E.84908
G1 X80.95 Y96.302 E.09114
G1 X83.698 Y99.05 E.12889
G1 X88.626 Y99.05 E.16349
G1 X99.05 Y88.626 E.48898
G1 X99.05 Y91.374 E.09114
G1 X88.626 Y80.95 E.48898
G1 X91.374 Y80.95 E.09114
G1 X80.95 Y91.374 E.48898
G1 X80.95 Y88.626 E.09114
G1 X91.374 Y99.05 E.48898
M73 P80 R3
G1 X96.302 Y99.05 E.16349
G1 X99.05 Y96.302 E.12889
G1 X99.05 Y99.05 E.09114
G1 X80.95 Y80.95 E.84908
G1 X83.698 Y80.95 E.09114
G1 X80.95 Y83.698 E.12889
G1 X80.95 Y85.326 E.05401
; CHANGE_LAYER
; Z_HEIGHT: 15.8
; LAYER_HEIGHT: 0.2
; WIPE_START
G1 F15476.087
G1 X80.95 Y83.698 E-.61876
G1 X81.213 Y83.435 E-.14124
; WIPE_END
G1 E-.04 F1800
; layer num/total_layer_count: 79/100
; update layer progress
M73 L79
M991 S0 P78 ;notify layer change
; OBJECT_ID: 15
M204 S10000
G17
G3 Z16 I-.803 J.915 P1  F42000
G1 X99.398 Y99.398 Z16
G1 Z15.8
G1 E.8 F1800
; FEATURE: Inner wall
G1 F3673
M204 S6000
G1 X80.602 Y99.398 E.62349
G1 X80.602 Y80.602 E.62349
G1 X99.398 Y80.602 E.62349
G1 X99.398 Y99.338 E.6215
M204 S250
G1 X99.79 Y99.79 F42000
; FEATURE: Outer wall
; LINE_WIDTH: 0.42
G1 F3673
M204 S5000
G1 X80.21 Y99.79 E.60164
G1 X80.21 Y80.21 E.60164
G1 X99.79 Y80.21 E.60164
G1 X99.79 Y99.73 E.5998
; WIPE_START
G1 F12000
M204 S6000
G1 X97.79 Y99.736 E-.76
; WIPE_END
G1 E-.04 F1800
M204 S10000
G17
G3 Z16.2 I1.217 J0 P1  F42000
;===================== date: 20250206 =====================

; don't support timelapse gcode in spiral_mode and by object sequence for I3 structure printer
; SKIPPABLE_START
; SKIPTYPE: timelapse
M622.1 S1 ; for prev firmware, default turned on
M1002 judge_flag timelapse_record_flag
M622 J1
G92 E0
G1 Z16.2
G1 X0 Y90 F18000 ; move to safe pos
G1 X-13.0 F3000 ; move to safe pos
M400
M1004 S5 P1  ; external shutter
M400 P300
M971 S11 C11 O0
G92 E0
G1 X0 F18000
M623

; SKIPTYPE: head_wrap_detect
M622.1 S1
M1002 judge_flag g39_3rd_layer_detect_flag
M622 J1
    ; enable nozzle clog detect at 3rd layer
    


    M622.1 S1
    M1002 judge_flag g39_detection_flag
    M622 J1
      
        M622.1 S0
        M1002 judge_flag g39_mass_exceed_flag
        M622 J1
        
            G392 S0
            M400
            G90
            M83
            M204 S5000
            G0 Z16.2 F4000
            G39.3 S1
            G0 Z16.2 F4000
            G392 S0
          
        M623
    
    M623
M623
; SKIPPABLE_END




G1 X80.95 Y85.326 F42000
G1 Z15.8
G1 E.8 F1800
; FEATURE: Sparse infill
; LINE_WIDTH: 0.45
G1 F3673
M204 S6000
G1 X80.95 Y83.698 E.05401
G1 X83.698 Y80.95 E.12889
G1 X80.95 Y80.95 E.09114
G1 X99.05 Y99.05 E.84908
G1 X99.05 Y96.302 E.09114
G1 X96.302 Y99.05 E.12889
G1 X91.374 Y99.05 E.16349
G1 X80.95 Y88.626 E.48898
G1 X80.95 Y91.374 E.09114
G1 X91.374 Y80.95 E.48898
G1 X88.626 Y80.95 E.09114
G1 X99.05 Y91.374 E.48898
G1 X99.05 Y88.626 E.09114
G1 X88.626 Y99.05 E.48898
G1 X83.698 Y99.05 E.16349
G1 X80.95 Y96.302 E.12889
G1 X80.95 Y99.05 E.09114
G1 X99.05 Y80.95 E.84908
G1 X96.302 Y80.95 E.09114
G1 X99.05 Y83.698 E.12889
G1 X99.05 Y85.326 E.05401
; CHANGE_LAYER
; Z_HEIGHT: 16
; LAYER_HEIGHT: 0.2
; WIPE_START
G1 F15476.087
G1 X99.05 Y83.698 E-.61876
G1 X98.787 Y83.435 E-.14124
; WIPE_END
G1 E-.04 F1800
; layer num/total_layer_count: 80/100
; update layer progress
M73 L80
M991 S0 P79 ;notify layer change
; OBJECT_ID: 15
M204 S10000
G17
G3 Z16.2 I-1.216 J.047 P1  F42000
G1 X99.398 Y99.398 Z16.2
G1 Z16
G1 E.8 F1800
; FEATURE: Inner wall
G1 F3683
M204 S6000
G1 X80.602 Y99.398 E.62349
G1 X80.602 Y80.602 E.62349
G1 X99.398 Y80.602 E.62349
G1 X99.398 Y99.338 E.6215
M204 S250
G1 X99.79 Y99.79 F42000
; FEATURE: Outer wall
; LINE_WIDTH: 0.42
G1 F3683
M204 S5000
G1 X80.21 Y99.79 E.60164
G1 X80.21 Y80.21 E.60164
G1 X99.79 Y80.21 E.60164
G1 X99.79 Y99.73 E.5998
; WIPE_START
G1 F12000
M204 S6000
G1 X97.79 Y99.736 E-.76
; WIPE_END
G1 E-.04 F1800
M204 S10000
G17
G3 Z16.4 I1.217 J0 P1  F42000
;===================== date: 20250206 =====================

; don't support timelapse gcode in spiral_mode and by object sequence for I3 structure printer
; SKIPPABLE_START
; SKIPTYPE: timelapse
M622.1 S1 ; for prev firmware, default turned on
M1002 judge_flag timelapse_record_flag
M622 J1
G92 E0
G1 Z16.4
G1 X0 Y90 F18000 ; move to safe pos
G1 X-13.0 F3000 ; move to safe pos
M400
M1004 S5 P1  ; external shutter
M400 P300
M971 S11 C11 O0
G92 E0
G1 X0 F18000
M623

; SKIPTYPE: head_wrap_detect
M622.1 S1
M1002 judge_flag g39_3rd_layer_detect_flag
M622 J1
    ; enable nozzle clog detect at 3rd layer
    


    M622.1 S1
    M1002 judge_flag g39_detection_flag
    M622 J1
      
        M622.1 S0
        M1002 judge_flag g39_mass_exceed_flag
        M622 J1
        
            G392 S0
            M400
            G90
            M83
            M204 S5000
            G0 Z16.4 F4000
            G39.3 S1
            G0 Z16.4 F4000
            G392 S0
          
        M623
    
    M623
M623
; SKIPPABLE_END




G1 X99.05 Y85.326 F42000
G1 Z16
G1 E.8 F1800
; FEATURE: Sparse infill
; LINE_WIDTH: 0.45
G1 F3683
M204 S6000
G1 X99.05 Y83.698 E.05401
G1 X96.302 Y80.95 E.12889
G1 X99.05 Y80.95 E.09114
M73 P81 R3
G1 X80.95 Y99.05 E.84908
G1 X80.95 Y96.302 E.09114
G1 X83.698 Y99.05 E.12889
G1 X88.626 Y99.05 E.16349
G1 X99.05 Y88.626 E.48898
G1 X99.05 Y91.374 E.09114
G1 X88.626 Y80.95 E.48898
G1 X91.374 Y80.95 E.09114
G1 X80.95 Y91.374 E.48898
G1 X80.95 Y88.626 E.09114
G1 X91.374 Y99.05 E.48898
G1 X96.302 Y99.05 E.16349
G1 X99.05 Y96.302 E.12889
G1 X99.05 Y99.05 E.09114
G1 X80.95 Y80.95 E.84908
G1 X83.698 Y80.95 E.09114
G1 X80.95 Y83.698 E.12889
G1 X80.95 Y85.326 E.05401
; CHANGE_LAYER
; Z_HEIGHT: 16.2
; LAYER_HEIGHT: 0.200001
; WIPE_START
G1 F15476.087
G1 X80.95 Y83.698 E-.61876
G1 X81.213 Y83.435 E-.14124
; WIPE_END
G1 E-.04 F1800
; layer num/total_layer_count: 81/100
; update layer progress
M73 L81
M991 S0 P80 ;notify layer change
; OBJECT_ID: 15
M204 S10000
G17
G3 Z16.4 I-.803 J.915 P1  F42000
G1 X99.398 Y99.398 Z16.4
G1 Z16.2
G1 E.8 F1800
; FEATURE: Inner wall
G1 F3673
M204 S6000
G1 X80.602 Y99.398 E.62349
G1 X80.602 Y80.602 E.62349
G1 X99.398 Y80.602 E.62349
G1 X99.398 Y99.338 E.6215
M204 S250
G1 X99.79 Y99.79 F42000
; FEATURE: Outer wall
; LINE_WIDTH: 0.42
G1 F3673
M204 S5000
G1 X80.21 Y99.79 E.60164
G1 X80.21 Y80.21 E.60164
G1 X99.79 Y80.21 E.60164
G1 X99.79 Y99.73 E.5998
; WIPE_START
G1 F12000
M204 S6000
G1 X97.79 Y99.736 E-.76
; WIPE_END
G1 E-.04 F1800
M204 S10000
G17
G3 Z16.6 I1.217 J0 P1  F42000
;===================== date: 20250206 =====================

; don't support timelapse gcode in spiral_mode and by object sequence for I3 structure printer
; SKIPPABLE_START
; SKIPTYPE: timelapse
M622.1 S1 ; for prev firmware, default turned on
M1002 judge_flag timelapse_record_flag
M622 J1
G92 E0
G1 Z16.6
G1 X0 Y90 F18000 ; move to safe pos
G1 X-13.0 F3000 ; move to safe pos
M400
M1004 S5 P1  ; external shutter
M400 P300
M971 S11 C11 O0
G92 E0
G1 X0 F18000
M623

; SKIPTYPE: head_wrap_detect
M622.1 S1
M1002 judge_flag g39_3rd_layer_detect_flag
M622 J1
    ; enable nozzle clog detect at 3rd layer
    


    M622.1 S1
    M1002 judge_flag g39_detection_flag
    M622 J1
      
        M622.1 S0
        M1002 judge_flag g39_mass_exceed_flag
        M622 J1
        
            G392 S0
            M400
            G90
            M83
            M204 S5000
            G0 Z16.6 F4000
            G39.3 S1
            G0 Z16.6 F4000
            G392 S0
          
        M623
    
    M623
M623
; SKIPPABLE_END




G1 X80.95 Y85.326 F42000
G1 Z16.2
G1 E.8 F1800
; FEATURE: Sparse infill
; LINE_WIDTH: 0.45
G1 F3673
M204 S6000
G1 X80.95 Y83.698 E.05401
G1 X83.698 Y80.95 E.12889
G1 X80.95 Y80.95 E.09114
G1 X99.05 Y99.05 E.84908
G1 X99.05 Y96.302 E.09114
G1 X96.302 Y99.05 E.12889
G1 X91.374 Y99.05 E.16349
G1 X80.95 Y88.626 E.48898
G1 X80.95 Y91.374 E.09114
G1 X91.374 Y80.95 E.48898
G1 X88.626 Y80.95 E.09114
G1 X99.05 Y91.374 E.48898
G1 X99.05 Y88.626 E.09114
G1 X88.626 Y99.05 E.48898
G1 X83.698 Y99.05 E.16349
G1 X80.95 Y96.302 E.12889
G1 X80.95 Y99.05 E.09114
G1 X99.05 Y80.95 E.84908
G1 X96.302 Y80.95 E.09114
G1 X99.05 Y83.698 E.12889
G1 X99.05 Y85.326 E.05401
; CHANGE_LAYER
; Z_HEIGHT: 16.4
; LAYER_HEIGHT: 0.199999
; WIPE_START
G1 F15476.087
G1 X99.05 Y83.698 E-.61876
G1 X98.787 Y83.435 E-.14124
; WIPE_END
G1 E-.04 F1800
; layer num/total_layer_count: 82/100
; update layer progress
M73 L82
M991 S0 P81 ;notify layer change
; OBJECT_ID: 15
M204 S10000
G17
G3 Z16.6 I-1.216 J.047 P1  F42000
G1 X99.398 Y99.398 Z16.6
G1 Z16.4
G1 E.8 F1800
; FEATURE: Inner wall
G1 F3683
M204 S6000
G1 X80.602 Y99.398 E.62349
G1 X80.602 Y80.602 E.62349
M73 P82 R3
G1 X99.398 Y80.602 E.62349
G1 X99.398 Y99.338 E.6215
M204 S250
G1 X99.79 Y99.79 F42000
; FEATURE: Outer wall
; LINE_WIDTH: 0.42
G1 F3683
M204 S5000
G1 X80.21 Y99.79 E.60164
G1 X80.21 Y80.21 E.60164
G1 X99.79 Y80.21 E.60164
G1 X99.79 Y99.73 E.5998
; WIPE_START
G1 F12000
M204 S6000
G1 X97.79 Y99.736 E-.76
; WIPE_END
G1 E-.04 F1800
M204 S10000
G17
G3 Z16.8 I1.217 J0 P1  F42000
;===================== date: 20250206 =====================

; don't support timelapse gcode in spiral_mode and by object sequence for I3 structure printer
; SKIPPABLE_START
; SKIPTYPE: timelapse
M622.1 S1 ; for prev firmware, default turned on
M1002 judge_flag timelapse_record_flag
M622 J1
G92 E0
G1 Z16.8
G1 X0 Y90 F18000 ; move to safe pos
G1 X-13.0 F3000 ; move to safe pos
M400
M1004 S5 P1  ; external shutter
M400 P300
M971 S11 C11 O0
G92 E0
G1 X0 F18000
M623

; SKIPTYPE: head_wrap_detect
M622.1 S1
M1002 judge_flag g39_3rd_layer_detect_flag
M622 J1
    ; enable nozzle clog detect at 3rd layer
    


    M622.1 S1
    M1002 judge_flag g39_detection_flag
    M622 J1
      
        M622.1 S0
        M1002 judge_flag g39_mass_exceed_flag
        M622 J1
        
            G392 S0
            M400
            G90
            M83
            M204 S5000
            G0 Z16.8 F4000
            G39.3 S1
            G0 Z16.8 F4000
            G392 S0
          
        M623
    
    M623
M623
; SKIPPABLE_END




G1 X99.05 Y85.326 F42000
G1 Z16.4
G1 E.8 F1800
; FEATURE: Sparse infill
; LINE_WIDTH: 0.45
G1 F3683
M204 S6000
G1 X99.05 Y83.698 E.05401
G1 X96.302 Y80.95 E.12889
G1 X99.05 Y80.95 E.09114
G1 X80.95 Y99.05 E.84908
G1 X80.95 Y96.302 E.09114
G1 X83.698 Y99.05 E.12889
G1 X88.626 Y99.05 E.16349
G1 X99.05 Y88.626 E.48898
G1 X99.05 Y91.374 E.09114
G1 X88.626 Y80.95 E.48898
G1 X91.374 Y80.95 E.09114
G1 X80.95 Y91.374 E.48898
G1 X80.95 Y88.626 E.09114
G1 X91.374 Y99.05 E.48898
G1 X96.302 Y99.05 E.16349
G1 X99.05 Y96.302 E.12889
G1 X99.05 Y99.05 E.09114
G1 X80.95 Y80.95 E.84908
G1 X83.698 Y80.95 E.09114
G1 X80.95 Y83.698 E.12889
G1 X80.95 Y85.326 E.05401
; CHANGE_LAYER
; Z_HEIGHT: 16.6
; LAYER_HEIGHT: 0.200001
; WIPE_START
G1 F15476.087
G1 X80.95 Y83.698 E-.61876
G1 X81.213 Y83.435 E-.14124
; WIPE_END
G1 E-.04 F1800
; layer num/total_layer_count: 83/100
; update layer progress
M73 L83
M991 S0 P82 ;notify layer change
; OBJECT_ID: 15
M204 S10000
G17
G3 Z16.8 I-.803 J.915 P1  F42000
G1 X99.398 Y99.398 Z16.8
G1 Z16.6
G1 E.8 F1800
; FEATURE: Inner wall
G1 F3673
M204 S6000
G1 X80.602 Y99.398 E.62349
G1 X80.602 Y80.602 E.62349
G1 X99.398 Y80.602 E.62349
G1 X99.398 Y99.338 E.6215
M204 S250
G1 X99.79 Y99.79 F42000
; FEATURE: Outer wall
; LINE_WIDTH: 0.42
G1 F3673
M204 S5000
G1 X80.21 Y99.79 E.60164
G1 X80.21 Y80.21 E.60164
G1 X99.79 Y80.21 E.60164
G1 X99.79 Y99.73 E.5998
; WIPE_START
G1 F12000
M204 S6000
G1 X97.79 Y99.736 E-.76
; WIPE_END
G1 E-.04 F1800
M204 S10000
G17
G3 Z17 I1.217 J0 P1  F42000
;===================== date: 20250206 =====================

; don't support timelapse gcode in spiral_mode and by object sequence for I3 structure printer
; SKIPPABLE_START
; SKIPTYPE: timelapse
M622.1 S1 ; for prev firmware, default turned on
M1002 judge_flag timelapse_record_flag
M622 J1
G92 E0
G1 Z17
G1 X0 Y90 F18000 ; move to safe pos
G1 X-13.0 F3000 ; move to safe pos
M400
M1004 S5 P1  ; external shutter
M400 P300
M971 S11 C11 O0
G92 E0
G1 X0 F18000
M623

; SKIPTYPE: head_wrap_detect
M622.1 S1
M1002 judge_flag g39_3rd_layer_detect_flag
M622 J1
    ; enable nozzle clog detect at 3rd layer
    


    M622.1 S1
    M1002 judge_flag g39_detection_flag
    M622 J1
      
        M622.1 S0
        M1002 judge_flag g39_mass_exceed_flag
        M622 J1
        
            G392 S0
            M400
            G90
            M83
            M204 S5000
            G0 Z17 F4000
            G39.3 S1
            G0 Z17 F4000
            G392 S0
          
        M623
    
    M623
M623
; SKIPPABLE_END




G1 X80.95 Y85.326 F42000
G1 Z16.6
G1 E.8 F1800
; FEATURE: Sparse infill
; LINE_WIDTH: 0.45
G1 F3673
M204 S6000
G1 X80.95 Y83.698 E.05401
G1 X83.698 Y80.95 E.12889
G1 X80.95 Y80.95 E.09114
G1 X99.05 Y99.05 E.84908
G1 X99.05 Y96.302 E.09114
G1 X96.302 Y99.05 E.12889
G1 X91.374 Y99.05 E.16349
G1 X80.95 Y88.626 E.48898
G1 X80.95 Y91.374 E.09114
G1 X91.374 Y80.95 E.48898
G1 X88.626 Y80.95 E.09114
G1 X99.05 Y91.374 E.48898
G1 X99.05 Y88.626 E.09114
G1 X88.626 Y99.05 E.48898
G1 X83.698 Y99.05 E.16349
G1 X80.95 Y96.302 E.12889
M73 P83 R3
G1 X80.95 Y99.05 E.09114
G1 X99.05 Y80.95 E.84908
G1 X96.302 Y80.95 E.09114
G1 X99.05 Y83.698 E.12889
G1 X99.05 Y85.326 E.05401
; CHANGE_LAYER
; Z_HEIGHT: 16.8
; LAYER_HEIGHT: 0.199999
; WIPE_START
G1 F15476.087
G1 X99.05 Y83.698 E-.61876
G1 X98.787 Y83.435 E-.14124
; WIPE_END
G1 E-.04 F1800
; layer num/total_layer_count: 84/100
; update layer progress
M73 L84
M991 S0 P83 ;notify layer change
; OBJECT_ID: 15
M204 S10000
G17
G3 Z17 I-1.216 J.047 P1  F42000
G1 X99.398 Y99.398 Z17
G1 Z16.8
G1 E.8 F1800
; FEATURE: Inner wall
G1 F3683
M204 S6000
G1 X80.602 Y99.398 E.62349
G1 X80.602 Y80.602 E.62349
G1 X99.398 Y80.602 E.62349
G1 X99.398 Y99.338 E.6215
M204 S250
G1 X99.79 Y99.79 F42000
; FEATURE: Outer wall
; LINE_WIDTH: 0.42
G1 F3683
M204 S5000
G1 X80.21 Y99.79 E.60164
G1 X80.21 Y80.21 E.60164
G1 X99.79 Y80.21 E.60164
G1 X99.79 Y99.73 E.5998
; WIPE_START
G1 F12000
M204 S6000
G1 X97.79 Y99.736 E-.76
; WIPE_END
G1 E-.04 F1800
M204 S10000
G17
G3 Z17.2 I1.217 J0 P1  F42000
;===================== date: 20250206 =====================

; don't support timelapse gcode in spiral_mode and by object sequence for I3 structure printer
; SKIPPABLE_START
; SKIPTYPE: timelapse
M622.1 S1 ; for prev firmware, default turned on
M1002 judge_flag timelapse_record_flag
M622 J1
G92 E0
G1 Z17.2
G1 X0 Y90 F18000 ; move to safe pos
G1 X-13.0 F3000 ; move to safe pos
M400
M1004 S5 P1  ; external shutter
M400 P300
M971 S11 C11 O0
G92 E0
G1 X0 F18000
M623

; SKIPTYPE: head_wrap_detect
M622.1 S1
M1002 judge_flag g39_3rd_layer_detect_flag
M622 J1
    ; enable nozzle clog detect at 3rd layer
    


    M622.1 S1
    M1002 judge_flag g39_detection_flag
    M622 J1
      
        M622.1 S0
        M1002 judge_flag g39_mass_exceed_flag
        M622 J1
        
            G392 S0
            M400
            G90
            M83
            M204 S5000
            G0 Z17.2 F4000
            G39.3 S1
            G0 Z17.2 F4000
            G392 S0
          
        M623
    
    M623
M623
; SKIPPABLE_END




G1 X99.05 Y85.326 F42000
G1 Z16.8
G1 E.8 F1800
; FEATURE: Sparse infill
; LINE_WIDTH: 0.45
G1 F3683
M204 S6000
G1 X99.05 Y83.698 E.05401
G1 X96.302 Y80.95 E.12889
G1 X99.05 Y80.95 E.09114
G1 X80.95 Y99.05 E.84908
G1 X80.95 Y96.302 E.09114
G1 X83.698 Y99.05 E.12889
G1 X88.626 Y99.05 E.16349
G1 X99.05 Y88.626 E.48898
G1 X99.05 Y91.374 E.09114
G1 X88.626 Y80.95 E.48898
G1 X91.374 Y80.95 E.09114
G1 X80.95 Y91.374 E.48898
G1 X80.95 Y88.626 E.09114
G1 X91.374 Y99.05 E.48898
G1 X96.302 Y99.05 E.16349
G1 X99.05 Y96.302 E.12889
G1 X99.05 Y99.05 E.09114
G1 X80.95 Y80.95 E.84908
G1 X83.698 Y80.95 E.09114
G1 X80.95 Y83.698 E.12889
G1 X80.95 Y85.326 E.05401
; CHANGE_LAYER
; Z_HEIGHT: 17
; LAYER_HEIGHT: 0.200001
; WIPE_START
G1 F15476.087
G1 X80.95 Y83.698 E-.61876
G1 X81.213 Y83.435 E-.14124
; WIPE_END
G1 E-.04 F1800
; layer num/total_layer_count: 85/100
; update layer progress
M73 L85
M991 S0 P84 ;notify layer change
; OBJECT_ID: 15
M204 S10000
G17
G3 Z17.2 I-.803 J.915 P1  F42000
G1 X99.398 Y99.398 Z17.2
G1 Z17
G1 E.8 F1800
; FEATURE: Inner wall
G1 F3673
M204 S6000
G1 X80.602 Y99.398 E.62349
G1 X80.602 Y80.602 E.62349
G1 X99.398 Y80.602 E.62349
G1 X99.398 Y99.338 E.6215
M204 S250
G1 X99.79 Y99.79 F42000
; FEATURE: Outer wall
; LINE_WIDTH: 0.42
G1 F3673
M204 S5000
G1 X80.21 Y99.79 E.60164
G1 X80.21 Y80.21 E.60164
G1 X99.79 Y80.21 E.60164
G1 X99.79 Y99.73 E.5998
; WIPE_START
G1 F12000
M204 S6000
G1 X97.79 Y99.736 E-.76
; WIPE_END
G1 E-.04 F1800
M204 S10000
G17
G3 Z17.4 I1.217 J0 P1  F42000
;===================== date: 20250206 =====================

; don't support timelapse gcode in spiral_mode and by object sequence for I3 structure printer
; SKIPPABLE_START
; SKIPTYPE: timelapse
M622.1 S1 ; for prev firmware, default turned on
M1002 judge_flag timelapse_record_flag
M622 J1
G92 E0
G1 Z17.4
G1 X0 Y90 F18000 ; move to safe pos
G1 X-13.0 F3000 ; move to safe pos
M400
M1004 S5 P1  ; external shutter
M400 P300
M971 S11 C11 O0
G92 E0
G1 X0 F18000
M623

; SKIPTYPE: head_wrap_detect
M622.1 S1
M1002 judge_flag g39_3rd_layer_detect_flag
M622 J1
    ; enable nozzle clog detect at 3rd layer
    


    M622.1 S1
    M1002 judge_flag g39_detection_flag
    M622 J1
      
        M622.1 S0
        M1002 judge_flag g39_mass_exceed_flag
        M622 J1
        
            G392 S0
            M400
            G90
            M83
            M204 S5000
            G0 Z17.4 F4000
            G39.3 S1
            G0 Z17.4 F4000
            G392 S0
          
        M623
    
    M623
M623
; SKIPPABLE_END




G1 X80.95 Y85.326 F42000
M73 P84 R3
G1 Z17
G1 E.8 F1800
; FEATURE: Sparse infill
; LINE_WIDTH: 0.45
G1 F3673
M204 S6000
G1 X80.95 Y83.698 E.05401
G1 X83.698 Y80.95 E.12889
G1 X80.95 Y80.95 E.09114
G1 X99.05 Y99.05 E.84908
G1 X99.05 Y96.302 E.09114
G1 X96.302 Y99.05 E.12889
G1 X91.374 Y99.05 E.16349
G1 X80.95 Y88.626 E.48898
G1 X80.95 Y91.374 E.09114
G1 X91.374 Y80.95 E.48898
G1 X88.626 Y80.95 E.09114
G1 X99.05 Y91.374 E.48898
G1 X99.05 Y88.626 E.09114
M73 P84 R2
G1 X88.626 Y99.05 E.48898
G1 X83.698 Y99.05 E.16349
G1 X80.95 Y96.302 E.12889
G1 X80.95 Y99.05 E.09114
G1 X99.05 Y80.95 E.84908
G1 X96.302 Y80.95 E.09114
G1 X99.05 Y83.698 E.12889
G1 X99.05 Y85.326 E.05401
; CHANGE_LAYER
; Z_HEIGHT: 17.2
; LAYER_HEIGHT: 0.200001
; WIPE_START
G1 F15476.087
G1 X99.05 Y83.698 E-.61876
G1 X98.787 Y83.435 E-.14124
; WIPE_END
G1 E-.04 F1800
; layer num/total_layer_count: 86/100
; update layer progress
M73 L86
M991 S0 P85 ;notify layer change
; OBJECT_ID: 15
M204 S10000
G17
G3 Z17.4 I-1.216 J.047 P1  F42000
G1 X99.398 Y99.398 Z17.4
G1 Z17.2
G1 E.8 F1800
; FEATURE: Inner wall
G1 F3683
M204 S6000
G1 X80.602 Y99.398 E.62349
G1 X80.602 Y80.602 E.62349
G1 X99.398 Y80.602 E.62349
G1 X99.398 Y99.338 E.6215
M204 S250
G1 X99.79 Y99.79 F42000
; FEATURE: Outer wall
; LINE_WIDTH: 0.42
G1 F3683
M204 S5000
G1 X80.21 Y99.79 E.60164
G1 X80.21 Y80.21 E.60164
G1 X99.79 Y80.21 E.60164
G1 X99.79 Y99.73 E.5998
; WIPE_START
G1 F12000
M204 S6000
G1 X97.79 Y99.736 E-.76
; WIPE_END
G1 E-.04 F1800
M204 S10000
G17
G3 Z17.6 I1.217 J0 P1  F42000
;===================== date: 20250206 =====================

; don't support timelapse gcode in spiral_mode and by object sequence for I3 structure printer
; SKIPPABLE_START
; SKIPTYPE: timelapse
M622.1 S1 ; for prev firmware, default turned on
M1002 judge_flag timelapse_record_flag
M622 J1
G92 E0
G1 Z17.6
G1 X0 Y90 F18000 ; move to safe pos
G1 X-13.0 F3000 ; move to safe pos
M400
M1004 S5 P1  ; external shutter
M400 P300
M971 S11 C11 O0
G92 E0
G1 X0 F18000
M623

; SKIPTYPE: head_wrap_detect
M622.1 S1
M1002 judge_flag g39_3rd_layer_detect_flag
M622 J1
    ; enable nozzle clog detect at 3rd layer
    


    M622.1 S1
    M1002 judge_flag g39_detection_flag
    M622 J1
      
        M622.1 S0
        M1002 judge_flag g39_mass_exceed_flag
        M622 J1
        
            G392 S0
            M400
            G90
            M83
            M204 S5000
            G0 Z17.6 F4000
            G39.3 S1
            G0 Z17.6 F4000
            G392 S0
          
        M623
    
    M623
M623
; SKIPPABLE_END




G1 X99.05 Y85.326 F42000
G1 Z17.2
G1 E.8 F1800
; FEATURE: Sparse infill
; LINE_WIDTH: 0.45
G1 F3683
M204 S6000
G1 X99.05 Y83.698 E.05401
G1 X96.302 Y80.95 E.12889
G1 X99.05 Y80.95 E.09114
G1 X80.95 Y99.05 E.84908
G1 X80.95 Y96.302 E.09114
G1 X83.698 Y99.05 E.12889
G1 X88.626 Y99.05 E.16349
G1 X99.05 Y88.626 E.48898
G1 X99.05 Y91.374 E.09114
G1 X88.626 Y80.95 E.48898
G1 X91.374 Y80.95 E.09114
G1 X80.95 Y91.374 E.48898
G1 X80.95 Y88.626 E.09114
G1 X91.374 Y99.05 E.48898
G1 X96.302 Y99.05 E.16349
G1 X99.05 Y96.302 E.12889
G1 X99.05 Y99.05 E.09114
G1 X80.95 Y80.95 E.84908
G1 X83.698 Y80.95 E.09114
G1 X80.95 Y83.698 E.12889
G1 X80.95 Y85.326 E.05401
; CHANGE_LAYER
; Z_HEIGHT: 17.4
; LAYER_HEIGHT: 0.199999
; WIPE_START
G1 F15476.087
G1 X80.95 Y83.698 E-.61876
G1 X81.213 Y83.435 E-.14124
; WIPE_END
G1 E-.04 F1800
; layer num/total_layer_count: 87/100
; update layer progress
M73 L87
M991 S0 P86 ;notify layer change
; OBJECT_ID: 15
M204 S10000
G17
G3 Z17.6 I-.803 J.915 P1  F42000
G1 X99.398 Y99.398 Z17.6
G1 Z17.4
G1 E.8 F1800
; FEATURE: Inner wall
G1 F3673
M204 S6000
G1 X80.602 Y99.398 E.62349
M73 P85 R2
G1 X80.602 Y80.602 E.62349
G1 X99.398 Y80.602 E.62349
G1 X99.398 Y99.338 E.6215
M204 S250
G1 X99.79 Y99.79 F42000
; FEATURE: Outer wall
; LINE_WIDTH: 0.42
G1 F3673
M204 S5000
G1 X80.21 Y99.79 E.60164
G1 X80.21 Y80.21 E.60164
G1 X99.79 Y80.21 E.60164
G1 X99.79 Y99.73 E.5998
; WIPE_START
G1 F12000
M204 S6000
G1 X97.79 Y99.736 E-.76
; WIPE_END
G1 E-.04 F1800
M204 S10000
G17
G3 Z17.8 I1.217 J0 P1  F42000
;===================== date: 20250206 =====================

; don't support timelapse gcode in spiral_mode and by object sequence for I3 structure printer
; SKIPPABLE_START
; SKIPTYPE: timelapse
M622.1 S1 ; for prev firmware, default turned on
M1002 judge_flag timelapse_record_flag
M622 J1
G92 E0
G1 Z17.8
G1 X0 Y90 F18000 ; move to safe pos
G1 X-13.0 F3000 ; move to safe pos
M400
M1004 S5 P1  ; external shutter
M400 P300
M971 S11 C11 O0
G92 E0
G1 X0 F18000
M623

; SKIPTYPE: head_wrap_detect
M622.1 S1
M1002 judge_flag g39_3rd_layer_detect_flag
M622 J1
    ; enable nozzle clog detect at 3rd layer
    


    M622.1 S1
    M1002 judge_flag g39_detection_flag
    M622 J1
      
        M622.1 S0
        M1002 judge_flag g39_mass_exceed_flag
        M622 J1
        
            G392 S0
            M400
            G90
            M83
            M204 S5000
            G0 Z17.8 F4000
            G39.3 S1
            G0 Z17.8 F4000
            G392 S0
          
        M623
    
    M623
M623
; SKIPPABLE_END




G1 X80.95 Y85.326 F42000
G1 Z17.4
G1 E.8 F1800
; FEATURE: Sparse infill
; LINE_WIDTH: 0.45
G1 F3673
M204 S6000
G1 X80.95 Y83.698 E.05401
G1 X83.698 Y80.95 E.12889
G1 X80.95 Y80.95 E.09114
G1 X99.05 Y99.05 E.84908
G1 X99.05 Y96.302 E.09114
G1 X96.302 Y99.05 E.12889
G1 X91.374 Y99.05 E.16349
G1 X80.95 Y88.626 E.48898
G1 X80.95 Y91.374 E.09114
G1 X91.374 Y80.95 E.48898
G1 X88.626 Y80.95 E.09114
G1 X99.05 Y91.374 E.48898
G1 X99.05 Y88.626 E.09114
G1 X88.626 Y99.05 E.48898
G1 X83.698 Y99.05 E.16349
G1 X80.95 Y96.302 E.12889
G1 X80.95 Y99.05 E.09114
G1 X99.05 Y80.95 E.84908
G1 X96.302 Y80.95 E.09114
G1 X99.05 Y83.698 E.12889
G1 X99.05 Y85.326 E.05401
; CHANGE_LAYER
; Z_HEIGHT: 17.6
; LAYER_HEIGHT: 0.200001
; WIPE_START
G1 F15476.087
G1 X99.05 Y83.698 E-.61876
G1 X98.787 Y83.435 E-.14124
; WIPE_END
G1 E-.04 F1800
; layer num/total_layer_count: 88/100
; update layer progress
M73 L88
M991 S0 P87 ;notify layer change
; OBJECT_ID: 15
M204 S10000
G17
G3 Z17.8 I-1.216 J.047 P1  F42000
G1 X99.398 Y99.398 Z17.8
G1 Z17.6
G1 E.8 F1800
; FEATURE: Inner wall
G1 F3683
M204 S6000
G1 X80.602 Y99.398 E.62349
G1 X80.602 Y80.602 E.62349
G1 X99.398 Y80.602 E.62349
G1 X99.398 Y99.338 E.6215
M204 S250
G1 X99.79 Y99.79 F42000
; FEATURE: Outer wall
; LINE_WIDTH: 0.42
G1 F3683
M204 S5000
G1 X80.21 Y99.79 E.60164
G1 X80.21 Y80.21 E.60164
G1 X99.79 Y80.21 E.60164
G1 X99.79 Y99.73 E.5998
; WIPE_START
G1 F12000
M204 S6000
G1 X97.79 Y99.736 E-.76
; WIPE_END
G1 E-.04 F1800
M204 S10000
G17
G3 Z18 I1.217 J0 P1  F42000
;===================== date: 20250206 =====================

; don't support timelapse gcode in spiral_mode and by object sequence for I3 structure printer
; SKIPPABLE_START
; SKIPTYPE: timelapse
M622.1 S1 ; for prev firmware, default turned on
M1002 judge_flag timelapse_record_flag
M622 J1
G92 E0
G1 Z18
G1 X0 Y90 F18000 ; move to safe pos
G1 X-13.0 F3000 ; move to safe pos
M400
M1004 S5 P1  ; external shutter
M400 P300
M971 S11 C11 O0
G92 E0
G1 X0 F18000
M623

; SKIPTYPE: head_wrap_detect
M622.1 S1
M1002 judge_flag g39_3rd_layer_detect_flag
M622 J1
    ; enable nozzle clog detect at 3rd layer
    


    M622.1 S1
    M1002 judge_flag g39_detection_flag
    M622 J1
      
        M622.1 S0
        M1002 judge_flag g39_mass_exceed_flag
        M622 J1
        
            G392 S0
            M400
            G90
            M83
            M204 S5000
            G0 Z18 F4000
            G39.3 S1
            G0 Z18 F4000
            G392 S0
          
        M623
    
    M623
M623
; SKIPPABLE_END




G1 X99.05 Y85.326 F42000
G1 Z17.6
G1 E.8 F1800
; FEATURE: Sparse infill
; LINE_WIDTH: 0.45
G1 F3683
M204 S6000
G1 X99.05 Y83.698 E.05401
G1 X96.302 Y80.95 E.12889
G1 X99.05 Y80.95 E.09114
G1 X80.95 Y99.05 E.84908
G1 X80.95 Y96.302 E.09114
G1 X83.698 Y99.05 E.12889
G1 X88.626 Y99.05 E.16349
G1 X99.05 Y88.626 E.48898
G1 X99.05 Y91.374 E.09114
G1 X88.626 Y80.95 E.48898
G1 X91.374 Y80.95 E.09114
G1 X80.95 Y91.374 E.48898
G1 X80.95 Y88.626 E.09114
G1 X91.374 Y99.05 E.48898
G1 X96.302 Y99.05 E.16349
G1 X99.05 Y96.302 E.12889
G1 X99.05 Y99.05 E.09114
G1 X80.95 Y80.95 E.84908
G1 X83.698 Y80.95 E.09114
G1 X80.95 Y83.698 E.12889
M73 P86 R2
G1 X80.95 Y85.326 E.05401
; CHANGE_LAYER
; Z_HEIGHT: 17.8
; LAYER_HEIGHT: 0.199999
; WIPE_START
G1 F15476.087
G1 X80.95 Y83.698 E-.61876
G1 X81.213 Y83.435 E-.14124
; WIPE_END
G1 E-.04 F1800
; layer num/total_layer_count: 89/100
; update layer progress
M73 L89
M991 S0 P88 ;notify layer change
; OBJECT_ID: 15
M204 S10000
G17
G3 Z18 I-.803 J.915 P1  F42000
G1 X99.398 Y99.398 Z18
G1 Z17.8
G1 E.8 F1800
; FEATURE: Inner wall
G1 F3673
M204 S6000
G1 X80.602 Y99.398 E.62349
G1 X80.602 Y80.602 E.62349
G1 X99.398 Y80.602 E.62349
G1 X99.398 Y99.338 E.6215
M204 S250
G1 X99.79 Y99.79 F42000
; FEATURE: Outer wall
; LINE_WIDTH: 0.42
G1 F3673
M204 S5000
G1 X80.21 Y99.79 E.60164
G1 X80.21 Y80.21 E.60164
G1 X99.79 Y80.21 E.60164
G1 X99.79 Y99.73 E.5998
; WIPE_START
G1 F12000
M204 S6000
G1 X97.79 Y99.736 E-.76
; WIPE_END
G1 E-.04 F1800
M204 S10000
G17
G3 Z18.2 I1.217 J0 P1  F42000
;===================== date: 20250206 =====================

; don't support timelapse gcode in spiral_mode and by object sequence for I3 structure printer
; SKIPPABLE_START
; SKIPTYPE: timelapse
M622.1 S1 ; for prev firmware, default turned on
M1002 judge_flag timelapse_record_flag
M622 J1
G92 E0
G1 Z18.2
G1 X0 Y90 F18000 ; move to safe pos
G1 X-13.0 F3000 ; move to safe pos
M400
M1004 S5 P1  ; external shutter
M400 P300
M971 S11 C11 O0
G92 E0
G1 X0 F18000
M623

; SKIPTYPE: head_wrap_detect
M622.1 S1
M1002 judge_flag g39_3rd_layer_detect_flag
M622 J1
    ; enable nozzle clog detect at 3rd layer
    


    M622.1 S1
    M1002 judge_flag g39_detection_flag
    M622 J1
      
        M622.1 S0
        M1002 judge_flag g39_mass_exceed_flag
        M622 J1
        
            G392 S0
            M400
            G90
            M83
            M204 S5000
            G0 Z18.2 F4000
            G39.3 S1
            G0 Z18.2 F4000
            G392 S0
          
        M623
    
    M623
M623
; SKIPPABLE_END




G1 X80.95 Y85.326 F42000
G1 Z17.8
G1 E.8 F1800
; FEATURE: Sparse infill
; LINE_WIDTH: 0.45
G1 F3673
M204 S6000
G1 X80.95 Y83.698 E.05401
G1 X83.698 Y80.95 E.12889
G1 X80.95 Y80.95 E.09114
G1 X99.05 Y99.05 E.84908
G1 X99.05 Y96.302 E.09114
G1 X96.302 Y99.05 E.12889
G1 X91.374 Y99.05 E.16349
G1 X80.95 Y88.626 E.48898
G1 X80.95 Y91.374 E.09114
G1 X91.374 Y80.95 E.48898
G1 X88.626 Y80.95 E.09114
G1 X99.05 Y91.374 E.48898
G1 X99.05 Y88.626 E.09114
G1 X88.626 Y99.05 E.48898
G1 X83.698 Y99.05 E.16349
G1 X80.95 Y96.302 E.12889
G1 X80.95 Y99.05 E.09114
G1 X99.05 Y80.95 E.84908
G1 X96.302 Y80.95 E.09114
G1 X99.05 Y83.698 E.12889
G1 X99.05 Y85.326 E.05401
; CHANGE_LAYER
; Z_HEIGHT: 18
; LAYER_HEIGHT: 0.200001
; WIPE_START
G1 F15476.087
G1 X99.05 Y83.698 E-.61876
G1 X98.787 Y83.435 E-.14124
; WIPE_END
G1 E-.04 F1800
; layer num/total_layer_count: 90/100
; update layer progress
M73 L90
M991 S0 P89 ;notify layer change
; OBJECT_ID: 15
M204 S10000
G17
G3 Z18.2 I-1.216 J.047 P1  F42000
G1 X99.398 Y99.398 Z18.2
G1 Z18
G1 E.8 F1800
; FEATURE: Inner wall
G1 F3683
M204 S6000
G1 X80.602 Y99.398 E.62349
G1 X80.602 Y80.602 E.62349
G1 X99.398 Y80.602 E.62349
G1 X99.398 Y99.338 E.6215
M204 S250
G1 X99.79 Y99.79 F42000
; FEATURE: Outer wall
; LINE_WIDTH: 0.42
G1 F3683
M204 S5000
G1 X80.21 Y99.79 E.60164
G1 X80.21 Y80.21 E.60164
G1 X99.79 Y80.21 E.60164
G1 X99.79 Y99.73 E.5998
; WIPE_START
G1 F12000
M204 S6000
G1 X97.79 Y99.736 E-.76
; WIPE_END
G1 E-.04 F1800
M204 S10000
G17
G3 Z18.4 I1.217 J0 P1  F42000
;===================== date: 20250206 =====================

; don't support timelapse gcode in spiral_mode and by object sequence for I3 structure printer
; SKIPPABLE_START
; SKIPTYPE: timelapse
M622.1 S1 ; for prev firmware, default turned on
M1002 judge_flag timelapse_record_flag
M622 J1
G92 E0
G1 Z18.4
G1 X0 Y90 F18000 ; move to safe pos
G1 X-13.0 F3000 ; move to safe pos
M400
M1004 S5 P1  ; external shutter
M400 P300
M971 S11 C11 O0
G92 E0
G1 X0 F18000
M623

; SKIPTYPE: head_wrap_detect
M622.1 S1
M1002 judge_flag g39_3rd_layer_detect_flag
M622 J1
    ; enable nozzle clog detect at 3rd layer
    


    M622.1 S1
    M1002 judge_flag g39_detection_flag
    M622 J1
      
        M622.1 S0
        M1002 judge_flag g39_mass_exceed_flag
        M622 J1
        
            G392 S0
            M400
            G90
            M83
            M204 S5000
            G0 Z18.4 F4000
            G39.3 S1
            G0 Z18.4 F4000
            G392 S0
          
        M623
    
    M623
M623
; SKIPPABLE_END




G1 X99.05 Y85.326 F42000
G1 Z18
G1 E.8 F1800
; FEATURE: Sparse infill
; LINE_WIDTH: 0.45
M73 P87 R2
G1 F3683
M204 S6000
G1 X99.05 Y83.698 E.05401
G1 X96.302 Y80.95 E.12889
G1 X99.05 Y80.95 E.09114
G1 X80.95 Y99.05 E.84908
G1 X80.95 Y96.302 E.09114
G1 X83.698 Y99.05 E.12889
G1 X88.626 Y99.05 E.16349
G1 X99.05 Y88.626 E.48898
G1 X99.05 Y91.374 E.09114
G1 X88.626 Y80.95 E.48898
G1 X91.374 Y80.95 E.09114
G1 X80.95 Y91.374 E.48898
G1 X80.95 Y88.626 E.09114
G1 X91.374 Y99.05 E.48898
G1 X96.302 Y99.05 E.16349
G1 X99.05 Y96.302 E.12889
G1 X99.05 Y99.05 E.09114
G1 X80.95 Y80.95 E.84908
G1 X83.698 Y80.95 E.09114
G1 X80.95 Y83.698 E.12889
G1 X80.95 Y85.326 E.05401
; CHANGE_LAYER
; Z_HEIGHT: 18.2
; LAYER_HEIGHT: 0.200001
; WIPE_START
G1 F15476.087
G1 X80.95 Y83.698 E-.61876
G1 X81.213 Y83.435 E-.14124
; WIPE_END
G1 E-.04 F1800
; layer num/total_layer_count: 91/100
; update layer progress
M73 L91
M991 S0 P90 ;notify layer change
; OBJECT_ID: 15
M204 S10000
G17
G3 Z18.4 I-.803 J.915 P1  F42000
G1 X99.398 Y99.398 Z18.4
G1 Z18.2
G1 E.8 F1800
; FEATURE: Inner wall
G1 F3673
M204 S6000
G1 X80.602 Y99.398 E.62349
G1 X80.602 Y80.602 E.62349
G1 X99.398 Y80.602 E.62349
G1 X99.398 Y99.338 E.6215
M204 S250
G1 X99.79 Y99.79 F42000
; FEATURE: Outer wall
; LINE_WIDTH: 0.42
G1 F3673
M204 S5000
G1 X80.21 Y99.79 E.60164
G1 X80.21 Y80.21 E.60164
G1 X99.79 Y80.21 E.60164
G1 X99.79 Y99.73 E.5998
; WIPE_START
G1 F12000
M204 S6000
G1 X97.79 Y99.736 E-.76
; WIPE_END
G1 E-.04 F1800
M204 S10000
G17
G3 Z18.6 I1.217 J0 P1  F42000
;===================== date: 20250206 =====================

; don't support timelapse gcode in spiral_mode and by object sequence for I3 structure printer
; SKIPPABLE_START
; SKIPTYPE: timelapse
M622.1 S1 ; for prev firmware, default turned on
M1002 judge_flag timelapse_record_flag
M622 J1
G92 E0
G1 Z18.6
G1 X0 Y90 F18000 ; move to safe pos
G1 X-13.0 F3000 ; move to safe pos
M400
M1004 S5 P1  ; external shutter
M400 P300
M971 S11 C11 O0
G92 E0
G1 X0 F18000
M623

; SKIPTYPE: head_wrap_detect
M622.1 S1
M1002 judge_flag g39_3rd_layer_detect_flag
M622 J1
    ; enable nozzle clog detect at 3rd layer
    


    M622.1 S1
    M1002 judge_flag g39_detection_flag
    M622 J1
      
        M622.1 S0
        M1002 judge_flag g39_mass_exceed_flag
        M622 J1
        
            G392 S0
            M400
            G90
            M83
            M204 S5000
            G0 Z18.6 F4000
            G39.3 S1
            G0 Z18.6 F4000
            G392 S0
          
        M623
    
    M623
M623
; SKIPPABLE_END




G1 X80.95 Y85.326 F42000
G1 Z18.2
G1 E.8 F1800
; FEATURE: Sparse infill
; LINE_WIDTH: 0.45
G1 F3673
M204 S6000
G1 X80.95 Y83.698 E.05401
G1 X83.698 Y80.95 E.12889
G1 X80.95 Y80.95 E.09114
G1 X99.05 Y99.05 E.84908
G1 X99.05 Y96.302 E.09114
G1 X96.302 Y99.05 E.12889
G1 X91.374 Y99.05 E.16349
G1 X80.95 Y88.626 E.48898
G1 X80.95 Y91.374 E.09114
G1 X91.374 Y80.95 E.48898
G1 X88.626 Y80.95 E.09114
G1 X99.05 Y91.374 E.48898
G1 X99.05 Y88.626 E.09114
G1 X88.626 Y99.05 E.48898
G1 X83.698 Y99.05 E.16349
G1 X80.95 Y96.302 E.12889
G1 X80.95 Y99.05 E.09114
G1 X99.05 Y80.95 E.84908
G1 X96.302 Y80.95 E.09114
G1 X99.05 Y83.698 E.12889
G1 X99.05 Y85.326 E.05401
; CHANGE_LAYER
; Z_HEIGHT: 18.4
; LAYER_HEIGHT: 0.199999
; WIPE_START
G1 F15476.087
G1 X99.05 Y83.698 E-.61876
G1 X98.787 Y83.435 E-.14124
; WIPE_END
G1 E-.04 F1800
; layer num/total_layer_count: 92/100
; update layer progress
M73 L92
M991 S0 P91 ;notify layer change
; OBJECT_ID: 15
M204 S10000
G17
G3 Z18.6 I-1.216 J.047 P1  F42000
G1 X99.398 Y99.398 Z18.6
G1 Z18.4
G1 E.8 F1800
; FEATURE: Inner wall
G1 F3683
M204 S6000
G1 X80.602 Y99.398 E.62349
G1 X80.602 Y80.602 E.62349
G1 X99.398 Y80.602 E.62349
M73 P88 R2
G1 X99.398 Y99.338 E.6215
M204 S250
G1 X99.79 Y99.79 F42000
; FEATURE: Outer wall
; LINE_WIDTH: 0.42
G1 F3683
M204 S5000
G1 X80.21 Y99.79 E.60164
G1 X80.21 Y80.21 E.60164
G1 X99.79 Y80.21 E.60164
G1 X99.79 Y99.73 E.5998
; WIPE_START
G1 F12000
M204 S6000
G1 X97.79 Y99.736 E-.76
; WIPE_END
G1 E-.04 F1800
M204 S10000
G17
G3 Z18.8 I1.217 J0 P1  F42000
;===================== date: 20250206 =====================

; don't support timelapse gcode in spiral_mode and by object sequence for I3 structure printer
; SKIPPABLE_START
; SKIPTYPE: timelapse
M622.1 S1 ; for prev firmware, default turned on
M1002 judge_flag timelapse_record_flag
M622 J1
G92 E0
G1 Z18.8
G1 X0 Y90 F18000 ; move to safe pos
G1 X-13.0 F3000 ; move to safe pos
M400
M1004 S5 P1  ; external shutter
M400 P300
M971 S11 C11 O0
G92 E0
G1 X0 F18000
M623

; SKIPTYPE: head_wrap_detect
M622.1 S1
M1002 judge_flag g39_3rd_layer_detect_flag
M622 J1
    ; enable nozzle clog detect at 3rd layer
    


    M622.1 S1
    M1002 judge_flag g39_detection_flag
    M622 J1
      
        M622.1 S0
        M1002 judge_flag g39_mass_exceed_flag
        M622 J1
        
            G392 S0
            M400
            G90
            M83
            M204 S5000
            G0 Z18.8 F4000
            G39.3 S1
            G0 Z18.8 F4000
            G392 S0
          
        M623
    
    M623
M623
; SKIPPABLE_END




G1 X99.05 Y85.326 F42000
G1 Z18.4
G1 E.8 F1800
; FEATURE: Sparse infill
; LINE_WIDTH: 0.45
G1 F3683
M204 S6000
G1 X99.05 Y83.698 E.05401
G1 X96.302 Y80.95 E.12889
G1 X99.05 Y80.95 E.09114
G1 X80.95 Y99.05 E.84908
G1 X80.95 Y96.302 E.09114
G1 X83.698 Y99.05 E.12889
G1 X88.626 Y99.05 E.16349
G1 X99.05 Y88.626 E.48898
G1 X99.05 Y91.374 E.09114
G1 X88.626 Y80.95 E.48898
G1 X91.374 Y80.95 E.09114
G1 X80.95 Y91.374 E.48898
G1 X80.95 Y88.626 E.09114
G1 X91.374 Y99.05 E.48898
G1 X96.302 Y99.05 E.16349
G1 X99.05 Y96.302 E.12889
G1 X99.05 Y99.05 E.09114
G1 X80.95 Y80.95 E.84908
G1 X83.698 Y80.95 E.09114
G1 X80.95 Y83.698 E.12889
G1 X80.95 Y85.326 E.05401
; CHANGE_LAYER
; Z_HEIGHT: 18.6
; LAYER_HEIGHT: 0.200001
; WIPE_START
G1 F15476.087
G1 X80.95 Y83.698 E-.61876
G1 X81.213 Y83.435 E-.14124
; WIPE_END
G1 E-.04 F1800
; layer num/total_layer_count: 93/100
; update layer progress
M73 L93
M991 S0 P92 ;notify layer change
; OBJECT_ID: 15
M204 S10000
G17
G3 Z18.8 I-.803 J.915 P1  F42000
G1 X99.398 Y99.398 Z18.8
G1 Z18.6
G1 E.8 F1800
; FEATURE: Inner wall
G1 F3673
M204 S6000
G1 X80.602 Y99.398 E.62349
G1 X80.602 Y80.602 E.62349
G1 X99.398 Y80.602 E.62349
G1 X99.398 Y99.338 E.6215
M204 S250
G1 X99.79 Y99.79 F42000
; FEATURE: Outer wall
; LINE_WIDTH: 0.42
G1 F3673
M204 S5000
G1 X80.21 Y99.79 E.60164
G1 X80.21 Y80.21 E.60164
G1 X99.79 Y80.21 E.60164
G1 X99.79 Y99.73 E.5998
; WIPE_START
G1 F12000
M204 S6000
G1 X97.79 Y99.736 E-.76
; WIPE_END
G1 E-.04 F1800
M204 S10000
G17
G3 Z19 I1.217 J0 P1  F42000
;===================== date: 20250206 =====================

; don't support timelapse gcode in spiral_mode and by object sequence for I3 structure printer
; SKIPPABLE_START
; SKIPTYPE: timelapse
M622.1 S1 ; for prev firmware, default turned on
M1002 judge_flag timelapse_record_flag
M622 J1
G92 E0
G1 Z19
G1 X0 Y90 F18000 ; move to safe pos
G1 X-13.0 F3000 ; move to safe pos
M400
M1004 S5 P1  ; external shutter
M400 P300
M971 S11 C11 O0
G92 E0
G1 X0 F18000
M623

; SKIPTYPE: head_wrap_detect
M622.1 S1
M1002 judge_flag g39_3rd_layer_detect_flag
M622 J1
    ; enable nozzle clog detect at 3rd layer
    


    M622.1 S1
    M1002 judge_flag g39_detection_flag
    M622 J1
      
        M622.1 S0
        M1002 judge_flag g39_mass_exceed_flag
        M622 J1
        
            G392 S0
            M400
            G90
            M83
            M204 S5000
            G0 Z19 F4000
            G39.3 S1
            G0 Z19 F4000
            G392 S0
          
        M623
    
    M623
M623
; SKIPPABLE_END




G1 X80.95 Y85.326 F42000
G1 Z18.6
G1 E.8 F1800
; FEATURE: Sparse infill
; LINE_WIDTH: 0.45
G1 F3673
M204 S6000
G1 X80.95 Y83.698 E.05401
G1 X83.698 Y80.95 E.12889
G1 X80.95 Y80.95 E.09114
G1 X99.05 Y99.05 E.84908
G1 X99.05 Y96.302 E.09114
G1 X96.302 Y99.05 E.12889
G1 X91.374 Y99.05 E.16349
G1 X80.95 Y88.626 E.48898
G1 X80.95 Y91.374 E.09114
G1 X91.374 Y80.95 E.48898
G1 X88.626 Y80.95 E.09114
G1 X99.05 Y91.374 E.48898
G1 X99.05 Y88.626 E.09114
G1 X88.626 Y99.05 E.48898
G1 X83.698 Y99.05 E.16349
G1 X80.95 Y96.302 E.12889
M73 P89 R2
G1 X80.95 Y99.05 E.09114
G1 X99.05 Y80.95 E.84908
G1 X96.302 Y80.95 E.09114
G1 X99.05 Y83.698 E.12889
G1 X99.05 Y85.326 E.05401
; CHANGE_LAYER
; Z_HEIGHT: 18.8
; LAYER_HEIGHT: 0.199999
; WIPE_START
G1 F15476.087
G1 X99.05 Y83.698 E-.61876
G1 X98.787 Y83.435 E-.14124
; WIPE_END
G1 E-.04 F1800
; layer num/total_layer_count: 94/100
; update layer progress
M73 L94
M991 S0 P93 ;notify layer change
; OBJECT_ID: 15
M204 S10000
G17
G3 Z19 I-1.216 J.047 P1  F42000
G1 X99.398 Y99.398 Z19
G1 Z18.8
G1 E.8 F1800
; FEATURE: Inner wall
G1 F3683
M204 S6000
G1 X80.602 Y99.398 E.62349
G1 X80.602 Y80.602 E.62349
G1 X99.398 Y80.602 E.62349
G1 X99.398 Y99.338 E.6215
M204 S250
G1 X99.79 Y99.79 F42000
; FEATURE: Outer wall
; LINE_WIDTH: 0.42
G1 F3683
M204 S5000
G1 X80.21 Y99.79 E.60164
G1 X80.21 Y80.21 E.60164
G1 X99.79 Y80.21 E.60164
G1 X99.79 Y99.73 E.5998
; WIPE_START
G1 F12000
M204 S6000
G1 X97.79 Y99.736 E-.76
; WIPE_END
G1 E-.04 F1800
M204 S10000
G17
G3 Z19.2 I1.217 J0 P1  F42000
;===================== date: 20250206 =====================

; don't support timelapse gcode in spiral_mode and by object sequence for I3 structure printer
; SKIPPABLE_START
; SKIPTYPE: timelapse
M622.1 S1 ; for prev firmware, default turned on
M1002 judge_flag timelapse_record_flag
M622 J1
G92 E0
G1 Z19.2
G1 X0 Y90 F18000 ; move to safe pos
G1 X-13.0 F3000 ; move to safe pos
M400
M1004 S5 P1  ; external shutter
M400 P300
M971 S11 C11 O0
G92 E0
G1 X0 F18000
M623

; SKIPTYPE: head_wrap_detect
M622.1 S1
M1002 judge_flag g39_3rd_layer_detect_flag
M622 J1
    ; enable nozzle clog detect at 3rd layer
    


    M622.1 S1
    M1002 judge_flag g39_detection_flag
    M622 J1
      
        M622.1 S0
        M1002 judge_flag g39_mass_exceed_flag
        M622 J1
        
            G392 S0
            M400
            G90
            M83
            M204 S5000
            G0 Z19.2 F4000
            G39.3 S1
            G0 Z19.2 F4000
            G392 S0
          
        M623
    
    M623
M623
; SKIPPABLE_END




G1 X99.05 Y85.326 F42000
G1 Z18.8
M73 P89 R1
G1 E.8 F1800
; FEATURE: Sparse infill
; LINE_WIDTH: 0.45
G1 F3683
M204 S6000
G1 X99.05 Y83.698 E.05401
G1 X96.302 Y80.95 E.12889
G1 X99.05 Y80.95 E.09114
G1 X80.95 Y99.05 E.84908
G1 X80.95 Y96.302 E.09114
G1 X83.698 Y99.05 E.12889
G1 X88.626 Y99.05 E.16349
G1 X99.05 Y88.626 E.48898
G1 X99.05 Y91.374 E.09114
G1 X88.626 Y80.95 E.48898
G1 X91.374 Y80.95 E.09114
G1 X80.95 Y91.374 E.48898
G1 X80.95 Y88.626 E.09114
G1 X91.374 Y99.05 E.48898
G1 X96.302 Y99.05 E.16349
G1 X99.05 Y96.302 E.12889
G1 X99.05 Y99.05 E.09114
G1 X80.95 Y80.95 E.84908
G1 X83.698 Y80.95 E.09114
G1 X80.95 Y83.698 E.12889
G1 X80.95 Y85.326 E.05401
; CHANGE_LAYER
; Z_HEIGHT: 19
; LAYER_HEIGHT: 0.200001
; WIPE_START
G1 F15476.087
G1 X80.95 Y83.698 E-.61876
G1 X81.213 Y83.435 E-.14124
; WIPE_END
G1 E-.04 F1800
; layer num/total_layer_count: 95/100
; update layer progress
M73 L95
M991 S0 P94 ;notify layer change
; OBJECT_ID: 15
M204 S10000
G17
G3 Z19.2 I-.803 J.915 P1  F42000
G1 X99.398 Y99.398 Z19.2
G1 Z19
G1 E.8 F1800
; FEATURE: Inner wall
G1 F4361
M204 S6000
G1 X80.602 Y99.398 E.62349
G1 X80.602 Y80.602 E.62349
G1 X99.398 Y80.602 E.62349
G1 X99.398 Y99.338 E.6215
M204 S250
G1 X99.79 Y99.79 F42000
; FEATURE: Outer wall
; LINE_WIDTH: 0.42
G1 F4361
M204 S5000
G1 X80.21 Y99.79 E.60164
G1 X80.21 Y80.21 E.60164
G1 X99.79 Y80.21 E.60164
G1 X99.79 Y99.73 E.5998
; WIPE_START
G1 F12000
M204 S6000
G1 X97.79 Y99.736 E-.76
; WIPE_END
G1 E-.04 F1800
M204 S10000
G17
G3 Z19.4 I1.217 J0 P1  F42000
;===================== date: 20250206 =====================

; don't support timelapse gcode in spiral_mode and by object sequence for I3 structure printer
; SKIPPABLE_START
; SKIPTYPE: timelapse
M622.1 S1 ; for prev firmware, default turned on
M1002 judge_flag timelapse_record_flag
M622 J1
G92 E0
G1 Z19.4
G1 X0 Y90 F18000 ; move to safe pos
G1 X-13.0 F3000 ; move to safe pos
M400
M1004 S5 P1  ; external shutter
M400 P300
M971 S11 C11 O0
G92 E0
G1 X0 F18000
M623

; SKIPTYPE: head_wrap_detect
M622.1 S1
M1002 judge_flag g39_3rd_layer_detect_flag
M622 J1
    ; enable nozzle clog detect at 3rd layer
    


    M622.1 S1
    M1002 judge_flag g39_detection_flag
    M622 J1
      
        M622.1 S0
        M1002 judge_flag g39_mass_exceed_flag
        M622 J1
        
            G392 S0
            M400
            G90
            M83
            M204 S5000
            G0 Z19.4 F4000
            G39.3 S1
            G0 Z19.4 F4000
            G392 S0
          
        M623
    
    M623
M623
; SKIPPABLE_END




M73 P90 R1
G1 X92.625 Y98.673 F42000
G1 Z19
G1 E.8 F1800
; FEATURE: Sparse infill
; LINE_WIDTH: 0.45
G1 F4361
M204 S6000
G1 X90.997 Y98.673 E.05401
G1 X81.328 Y89.003 E.4536
G1 X81.328 Y90.997 E.06611
G1 X90.997 Y81.328 E.45359
G1 X89.003 Y81.328 E.06611
G1 X98.673 Y90.997 E.4536
G1 X98.673 Y89.003 E.06612
G1 X89.003 Y98.673 E.4536
G1 X83.321 Y98.673 E.18851
G1 X81.328 Y96.679 E.0935
G1 X81.328 Y98.672 E.06611
G1 X98.673 Y81.328 E.81369
G1 X96.679 Y81.328 E.06611
G1 X98.673 Y83.321 E.0935
G1 X98.673 Y84.949 E.05401
M204 S10000
G1 X99.008 Y80.992 F42000
; FEATURE: Floating vertical shell
; LINE_WIDTH: 0.383153
G1 F4361
M204 S6000
G1 X98.876 Y80.965 E.00373
G1 X81.124 Y80.965 E.49217
G1 X80.992 Y80.992 E.00373
G1 X80.965 Y81.124 E.00373
G1 X80.965 Y98.876 E.49217
G1 X80.992 Y99.008 E.00373
G1 X81.124 Y99.035 E.00373
G1 X98.876 Y99.035 E.49217
G1 X99.008 Y99.008 E.00373
G1 X99.035 Y98.876 E.00373
G1 X99.035 Y81.124 E.49217
G1 X99.02 Y81.051 E.00207
M204 S10000
G1 X81.328 Y84.949 F42000
; FEATURE: Sparse infill
; LINE_WIDTH: 0.45
G1 F4361
M204 S6000
G1 X81.328 Y83.321 E.05401
G1 X83.321 Y81.328 E.0935
G1 X81.328 Y81.328 E.06611
G1 X98.673 Y98.673 E.81369
G1 X96.679 Y98.673 E.06612
G1 X98.673 Y96.679 E.0935
G1 X98.673 Y95.051 E.05401
M106 S255
; CHANGE_LAYER
; Z_HEIGHT: 19.2
; LAYER_HEIGHT: 0.200001
; WIPE_START
G1 F15476.087
G1 X98.673 Y96.679 E-.61876
G1 X98.41 Y96.942 E-.14124
; WIPE_END
G1 E-.04 F1800
; layer num/total_layer_count: 96/100
; update layer progress
M73 L96
M991 S0 P95 ;notify layer change
M106 S255
; OBJECT_ID: 15
M204 S10000
G17
G3 Z19.4 I-1.129 J.454 P1  F42000
G1 X99.398 Y99.398 Z19.4
G1 Z19.2
G1 E.8 F1800
; FEATURE: Inner wall
G1 F15476.087
M204 S6000
G1 X80.602 Y99.398 E.62349
G1 X80.602 Y80.602 E.62349
G1 X99.398 Y80.602 E.62349
G1 X99.398 Y99.338 E.6215
M204 S250
G1 X99.79 Y99.79 F42000
; FEATURE: Outer wall
; LINE_WIDTH: 0.42
G1 F12000
M204 S5000
G1 X80.21 Y99.79 E.60164
G1 X80.21 Y80.21 E.60164
G1 X99.79 Y80.21 E.60164
G1 X99.79 Y99.73 E.5998
; WIPE_START
M204 S6000
G1 X97.79 Y99.736 E-.76
; WIPE_END
G1 E-.04 F1800
M204 S10000
G17
G3 Z19.6 I1.217 J0 P1  F42000
;===================== date: 20250206 =====================

; don't support timelapse gcode in spiral_mode and by object sequence for I3 structure printer
; SKIPPABLE_START
; SKIPTYPE: timelapse
M622.1 S1 ; for prev firmware, default turned on
M1002 judge_flag timelapse_record_flag
M622 J1
G92 E0
G1 Z19.6
G1 X0 Y90 F18000 ; move to safe pos
G1 X-13.0 F3000 ; move to safe pos
M400
M1004 S5 P1  ; external shutter
M400 P300
M971 S11 C11 O0
G92 E0
G1 X0 F18000
M623

; SKIPTYPE: head_wrap_detect
M622.1 S1
M1002 judge_flag g39_3rd_layer_detect_flag
M622 J1
    ; enable nozzle clog detect at 3rd layer
    


    M622.1 S1
    M1002 judge_flag g39_detection_flag
    M622 J1
      
        M622.1 S0
        M1002 judge_flag g39_mass_exceed_flag
        M622 J1
        
            G392 S0
            M400
            G90
            M83
            M204 S5000
            G0 Z19.6 F4000
            G39.3 S1
            G0 Z19.6 F4000
            G392 S0
          
        M623
    
    M623
M623
; SKIPPABLE_END




G1 X98.318 Y99.231 F42000
G1 Z19.2
G1 E.8 F1800
; FEATURE: Bridge
; LINE_WIDTH: 0.40124
; LAYER_HEIGHT: 0.4
G1 F3000
M204 S6000
G1 X99.028 Y98.521 E.05171
G1 X99.028 Y97.883 E.03288
G1 X97.883 Y99.028 E.08345
G1 X97.245 Y99.028 E.03288
G1 X99.028 Y97.245 E.12995
G1 X99.028 Y96.606 E.03288
G1 X96.606 Y99.028 E.17644
G1 X95.968 Y99.028 E.03288
G1 X99.028 Y95.968 E.22294
G1 X99.028 Y95.33 E.03288
G1 X95.33 Y99.028 E.26943
G1 X94.692 Y99.028 E.03288
G1 X99.028 Y94.692 E.31592
G1 X99.028 Y94.054 E.03288
G1 X94.054 Y99.028 E.36242
G1 X93.416 Y99.028 E.03288
G1 X99.028 Y93.416 E.40891
G1 X99.028 Y92.778 E.03288
G1 X92.778 Y99.028 E.45541
G1 X92.139 Y99.028 E.03288
G1 X99.028 Y92.139 E.5019
M73 P91 R1
G1 X99.028 Y91.501 E.03288
G1 X91.501 Y99.028 E.54839
G1 X90.863 Y99.028 E.03288
G1 X99.028 Y90.863 E.59489
G1 X99.028 Y90.225 E.03288
G1 X90.225 Y99.028 E.64138
G1 X89.587 Y99.028 E.03288
G1 X99.028 Y89.587 E.68788
G1 X99.028 Y88.949 E.03288
G1 X88.949 Y99.028 E.73437
G1 X88.311 Y99.028 E.03288
G1 X99.028 Y88.311 E.78086
G1 X99.028 Y87.672 E.03288
G1 X87.672 Y99.028 E.82736
G1 X87.034 Y99.028 E.03288
G1 X99.028 Y87.034 E.87385
G1 X99.028 Y86.396 E.03288
G1 X86.396 Y99.028 E.92035
G1 X85.758 Y99.028 E.03288
G1 X99.028 Y85.758 E.96684
G1 X99.028 Y85.12 E.03288
G1 X85.12 Y99.028 E1.01333
G1 X84.482 Y99.028 E.03288
G1 X99.028 Y84.482 E1.05983
G1 X99.028 Y83.843 E.03288
G1 X83.843 Y99.028 E1.10632
G1 X83.205 Y99.028 E.03288
G1 X99.028 Y83.205 E1.15281
G1 X99.028 Y82.567 E.03288
G1 X82.567 Y99.028 E1.19931
G1 X81.929 Y99.028 E.03288
G1 X99.028 Y81.929 E1.2458
G1 X99.028 Y81.291 E.03288
G1 X81.291 Y99.028 E1.2923
G1 X80.972 Y99.028 E.01644
G1 X80.972 Y98.709 E.01644
G1 X98.709 Y80.972 E1.2923
G1 X98.071 Y80.972 E.03288
G1 X80.972 Y98.071 E1.2458
G1 X80.972 Y97.433 E.03288
G1 X97.433 Y80.972 E1.19931
G1 X96.795 Y80.972 E.03288
G1 X80.972 Y96.795 E1.15282
G1 X80.972 Y96.157 E.03288
G1 X96.157 Y80.972 E1.10632
G1 X95.518 Y80.972 E.03288
G1 X80.972 Y95.518 E1.05983
G1 X80.972 Y94.88 E.03288
G1 X94.88 Y80.972 E1.01333
G1 X94.242 Y80.972 E.03288
G1 X80.972 Y94.242 E.96684
G1 X80.972 Y93.604 E.03288
G1 X93.604 Y80.972 E.92035
G1 X92.966 Y80.972 E.03288
G1 X80.972 Y92.966 E.87385
G1 X80.972 Y92.328 E.03288
G1 X92.328 Y80.972 E.82736
G1 X91.69 Y80.972 E.03288
G1 X80.972 Y91.69 E.78086
G1 X80.972 Y91.051 E.03288
G1 X91.051 Y80.972 E.73437
G1 X90.413 Y80.972 E.03288
G1 X80.972 Y90.413 E.68788
G1 X80.972 Y89.775 E.03288
G1 X89.775 Y80.972 E.64138
G1 X89.137 Y80.972 E.03288
G1 X80.972 Y89.137 E.59489
G1 X80.972 Y88.499 E.03288
G1 X88.499 Y80.972 E.54839
G1 X87.861 Y80.972 E.03288
G1 X80.972 Y87.861 E.5019
G1 X80.972 Y87.222 E.03288
G1 X87.222 Y80.972 E.45541
G1 X86.584 Y80.972 E.03288
G1 X80.972 Y86.584 E.40891
G1 X80.972 Y85.946 E.03288
G1 X85.946 Y80.972 E.36242
G1 X85.308 Y80.972 E.03288
G1 X80.972 Y85.308 E.31592
G1 X80.972 Y84.67 E.03288
G1 X84.67 Y80.972 E.26943
G1 X84.032 Y80.972 E.03288
G1 X80.972 Y84.032 E.22294
G1 X80.972 Y83.394 E.03288
G1 X83.394 Y80.972 E.17644
M73 P92 R1
G1 X82.755 Y80.972 E.03288
G1 X80.972 Y82.755 E.12995
G1 X80.972 Y82.117 E.03288
G1 X82.117 Y80.972 E.08346
G1 X81.479 Y80.972 E.03288
G1 X80.769 Y81.682 E.05171
M106 S196.35
; CHANGE_LAYER
; Z_HEIGHT: 19.4
; LAYER_HEIGHT: 0.199999
; WIPE_START
G1 F3000
G1 X81.479 Y80.972 E-.38145
G1 X82.117 Y80.972 E-.2425
G1 X81.864 Y81.225 E-.13605
; WIPE_END
G1 E-.04 F1800
; layer num/total_layer_count: 97/100
; update layer progress
M73 L97
M991 S0 P96 ;notify layer change
M106 S201.45
; OBJECT_ID: 15
M204 S10000
G17
G3 Z19.6 I-.876 J.845 P1  F42000
G1 X99.398 Y99.398 Z19.6
G1 Z19.4
G1 E.8 F1800
; FEATURE: Inner wall
; LINE_WIDTH: 0.45
G1 F12515
M204 S6000
G1 X80.602 Y99.398 E.62349
G1 X80.602 Y80.602 E.62349
G1 X99.398 Y80.602 E.62349
G1 X99.398 Y99.338 E.6215
M204 S250
G1 X99.79 Y99.79 F42000
; FEATURE: Outer wall
; LINE_WIDTH: 0.42
G1 F12000
M204 S5000
G1 X80.21 Y99.79 E.60164
G1 X80.21 Y80.21 E.60164
G1 X99.79 Y80.21 E.60164
G1 X99.79 Y99.73 E.5998
; WIPE_START
M204 S6000
G1 X97.79 Y99.736 E-.76
; WIPE_END
G1 E-.04 F1800
M204 S10000
G17
G3 Z19.8 I1.217 J0 P1  F42000
;===================== date: 20250206 =====================

; don't support timelapse gcode in spiral_mode and by object sequence for I3 structure printer
; SKIPPABLE_START
; SKIPTYPE: timelapse
M622.1 S1 ; for prev firmware, default turned on
M1002 judge_flag timelapse_record_flag
M622 J1
G92 E0
G1 Z19.8
G1 X0 Y90 F18000 ; move to safe pos
G1 X-13.0 F3000 ; move to safe pos
M400
M1004 S5 P1  ; external shutter
M400 P300
M971 S11 C11 O0
G92 E0
G1 X0 F18000
M623

; SKIPTYPE: head_wrap_detect
M622.1 S1
M1002 judge_flag g39_3rd_layer_detect_flag
M622 J1
    ; enable nozzle clog detect at 3rd layer
    


    M622.1 S1
    M1002 judge_flag g39_detection_flag
    M622 J1
      
        M622.1 S0
        M1002 judge_flag g39_mass_exceed_flag
        M622 J1
        
            G392 S0
            M400
            G90
            M83
            M204 S5000
            G0 Z19.8 F4000
            G39.3 S1
            G0 Z19.8 F4000
            G392 S0
          
        M623
    
    M623
M623
; SKIPPABLE_END




G1 X80.766 Y98.467 F42000
G1 Z19.4
G1 E.8 F1800
; FEATURE: Internal solid infill
; LINE_WIDTH: 0.42222
G1 F12515
M204 S6000
G1 X81.363 Y99.065 E.02612
G1 X81.9 Y99.065 E.01658
G1 X80.935 Y98.1 E.04215
G1 X80.935 Y97.564 E.01658
G1 X82.436 Y99.065 E.0656
G1 X82.973 Y99.065 E.01658
G1 X80.935 Y97.027 E.08905
G1 X80.935 Y96.491 E.01658
G1 X83.509 Y99.065 E.11249
G1 X84.045 Y99.065 E.01658
G1 X80.935 Y95.955 E.13594
G1 X80.935 Y95.418 E.01658
G1 X84.582 Y99.065 E.15939
G1 X85.118 Y99.065 E.01658
G1 X80.935 Y94.882 E.18284
G1 X80.935 Y94.345 E.01658
G1 X85.655 Y99.065 E.20628
G1 X86.191 Y99.065 E.01658
G1 X80.935 Y93.809 E.22973
G1 X80.935 Y93.273 E.01658
G1 X86.727 Y99.065 E.25318
G1 X87.264 Y99.065 E.01658
G1 X80.935 Y92.736 E.27662
G1 X80.935 Y92.2 E.01658
G1 X87.8 Y99.065 E.30007
G1 X88.337 Y99.065 E.01658
G1 X80.935 Y91.663 E.32352
G1 X80.935 Y91.127 E.01658
G1 X88.873 Y99.065 E.34696
G1 X89.409 Y99.065 E.01658
G1 X80.935 Y90.591 E.37041
G1 X80.935 Y90.054 E.01658
G1 X89.946 Y99.065 E.39386
G1 X90.482 Y99.065 E.01658
G1 X80.935 Y89.518 E.4173
G1 X80.935 Y88.981 E.01658
G1 X91.019 Y99.065 E.44075
G1 X91.555 Y99.065 E.01658
G1 X80.935 Y88.445 E.4642
G1 X80.935 Y87.909 E.01658
G1 X92.092 Y99.065 E.48764
G1 X92.628 Y99.065 E.01658
G1 X80.935 Y87.372 E.51109
G1 X80.935 Y86.836 E.01658
G1 X93.164 Y99.065 E.53454
G1 X93.701 Y99.065 E.01658
G1 X80.935 Y86.299 E.55799
G1 X80.935 Y85.763 E.01658
G1 X94.237 Y99.065 E.58143
G1 X94.774 Y99.065 E.01658
G1 X80.935 Y85.226 E.60488
G1 X80.935 Y84.69 E.01658
G1 X95.31 Y99.065 E.62833
G1 X95.846 Y99.065 E.01658
G1 X80.935 Y84.154 E.65177
G1 X80.935 Y83.617 E.01658
G1 X96.383 Y99.065 E.67522
G1 X96.919 Y99.065 E.01658
G1 X80.935 Y83.081 E.69867
G1 X80.935 Y82.544 E.01658
G1 X97.456 Y99.065 E.72211
G1 X97.992 Y99.065 E.01658
G1 X80.935 Y82.008 E.74556
G1 X80.935 Y81.472 E.01658
G1 X98.528 Y99.065 E.76901
G1 X99.065 Y99.065 E.01657
G1 X80.936 Y80.935 E.79244
G1 X81.472 Y80.935 E.01658
G1 X99.065 Y98.528 E.76899
G1 X99.065 Y97.992 E.01658
G1 X82.008 Y80.935 E.74555
G1 X82.545 Y80.935 E.01658
G1 X99.065 Y97.455 E.7221
G1 X99.065 Y96.919 E.01658
M73 P93 R1
G1 X83.081 Y80.935 E.69865
G1 X83.618 Y80.935 E.01658
G1 X99.065 Y96.382 E.67521
G1 X99.065 Y95.846 E.01658
G1 X84.154 Y80.935 E.65176
G1 X84.69 Y80.935 E.01658
G1 X99.065 Y95.31 E.62831
G1 X99.065 Y94.773 E.01658
G1 X85.227 Y80.935 E.60486
G1 X85.763 Y80.935 E.01658
G1 X99.065 Y94.237 E.58142
G1 X99.065 Y93.7 E.01658
G1 X86.3 Y80.935 E.55797
G1 X86.836 Y80.935 E.01658
G1 X99.065 Y93.164 E.53452
G1 X99.065 Y92.628 E.01658
G1 X87.372 Y80.935 E.51108
G1 X87.909 Y80.935 E.01658
G1 X99.065 Y92.091 E.48763
G1 X99.065 Y91.555 E.01658
G1 X88.445 Y80.935 E.46418
G1 X88.982 Y80.935 E.01658
G1 X99.065 Y91.018 E.44074
G1 X99.065 Y90.482 E.01658
G1 X89.518 Y80.935 E.41729
G1 X90.054 Y80.935 E.01658
G1 X99.065 Y89.946 E.39384
G1 X99.065 Y89.409 E.01658
G1 X90.591 Y80.935 E.3704
G1 X91.127 Y80.935 E.01658
G1 X99.065 Y88.873 E.34695
G1 X99.065 Y88.336 E.01658
G1 X91.664 Y80.935 E.3235
G1 X92.2 Y80.935 E.01658
G1 X99.065 Y87.8 E.30006
G1 X99.065 Y87.263 E.01658
G1 X92.737 Y80.935 E.27661
G1 X93.273 Y80.935 E.01658
G1 X99.065 Y86.727 E.25316
G1 X99.065 Y86.191 E.01658
G1 X93.809 Y80.935 E.22971
G1 X94.346 Y80.935 E.01658
G1 X99.065 Y85.654 E.20627
G1 X99.065 Y85.118 E.01658
G1 X94.882 Y80.935 E.18282
G1 X95.419 Y80.935 E.01658
G1 X99.065 Y84.581 E.15937
G1 X99.065 Y84.045 E.01658
G1 X95.955 Y80.935 E.13593
G1 X96.491 Y80.935 E.01658
G1 X99.065 Y83.509 E.11248
G1 X99.065 Y82.972 E.01658
G1 X97.028 Y80.935 E.08903
G1 X97.564 Y80.935 E.01658
G1 X99.065 Y82.436 E.06559
G1 X99.065 Y81.899 E.01658
G1 X98.101 Y80.935 E.04214
G1 X98.637 Y80.935 E.01658
G1 X99.234 Y81.533 E.02611
; CHANGE_LAYER
; Z_HEIGHT: 19.6
; LAYER_HEIGHT: 0.200001
; WIPE_START
G1 F15000
G1 X98.637 Y80.935 E-.321
G1 X98.101 Y80.935 E-.20384
G1 X98.538 Y81.373 E-.23517
; WIPE_END
G1 E-.04 F1800
; layer num/total_layer_count: 98/100
; update layer progress
M73 L98
M991 S0 P97 ;notify layer change
; OBJECT_ID: 15
M204 S10000
G17
G3 Z19.8 I-1.216 J.058 P1  F42000
G1 X99.398 Y99.398 Z19.8
G1 Z19.6
G1 E.8 F1800
; FEATURE: Inner wall
; LINE_WIDTH: 0.45
G1 F12467
M204 S6000
G1 X80.602 Y99.398 E.62349
G1 X80.602 Y80.602 E.62349
G1 X99.398 Y80.602 E.62349
G1 X99.398 Y99.338 E.6215
M204 S250
M73 P94 R1
G1 X99.79 Y99.79 F42000
; FEATURE: Outer wall
; LINE_WIDTH: 0.42
G1 F12000
M204 S5000
G1 X80.21 Y99.79 E.60164
G1 X80.21 Y80.21 E.60164
G1 X99.79 Y80.21 E.60164
G1 X99.79 Y99.73 E.5998
; WIPE_START
M204 S6000
G1 X97.79 Y99.736 E-.76
; WIPE_END
G1 E-.04 F1800
M204 S10000
G17
G3 Z20 I1.217 J0 P1  F42000
;===================== date: 20250206 =====================

; don't support timelapse gcode in spiral_mode and by object sequence for I3 structure printer
; SKIPPABLE_START
; SKIPTYPE: timelapse
M622.1 S1 ; for prev firmware, default turned on
M1002 judge_flag timelapse_record_flag
M622 J1
G92 E0
G1 Z20
G1 X0 Y90 F18000 ; move to safe pos
G1 X-13.0 F3000 ; move to safe pos
M400
M1004 S5 P1  ; external shutter
M400 P300
M971 S11 C11 O0
G92 E0
G1 X0 F18000
M623

; SKIPTYPE: head_wrap_detect
M622.1 S1
M1002 judge_flag g39_3rd_layer_detect_flag
M622 J1
    ; enable nozzle clog detect at 3rd layer
    


    M622.1 S1
    M1002 judge_flag g39_detection_flag
    M622 J1
      
        M622.1 S0
        M1002 judge_flag g39_mass_exceed_flag
        M622 J1
        
            G392 S0
            M400
            G90
            M83
            M204 S5000
            G0 Z20 F4000
            G39.3 S1
            G0 Z20 F4000
            G392 S0
          
        M623
    
    M623
M623
; SKIPPABLE_END




G1 X98.467 Y99.234 F42000
G1 Z19.6
G1 E.8 F1800
; FEATURE: Internal solid infill
; LINE_WIDTH: 0.42222
G1 F12467
M204 S6000
G1 X99.065 Y98.637 E.02611
G1 X99.065 Y98.101 E.01658
G1 X98.101 Y99.065 E.04214
G1 X97.564 Y99.065 E.01658
G1 X99.065 Y97.564 E.06559
G1 X99.065 Y97.028 E.01658
G1 X97.028 Y99.065 E.08903
G1 X96.491 Y99.065 E.01658
G1 X99.065 Y96.491 E.11248
G1 X99.065 Y95.955 E.01658
G1 X95.955 Y99.065 E.13593
G1 X95.419 Y99.065 E.01658
G1 X99.065 Y95.419 E.15937
G1 X99.065 Y94.882 E.01658
G1 X94.882 Y99.065 E.18282
G1 X94.346 Y99.065 E.01658
G1 X99.065 Y94.346 E.20627
G1 X99.065 Y93.809 E.01658
G1 X93.809 Y99.065 E.22971
G1 X93.273 Y99.065 E.01658
G1 X99.065 Y93.273 E.25316
G1 X99.065 Y92.737 E.01658
G1 X92.737 Y99.065 E.27661
G1 X92.2 Y99.065 E.01658
G1 X99.065 Y92.2 E.30005
G1 X99.065 Y91.664 E.01658
G1 X91.664 Y99.065 E.3235
G1 X91.127 Y99.065 E.01658
G1 X99.065 Y91.127 E.34695
G1 X99.065 Y90.591 E.01658
G1 X90.591 Y99.065 E.3704
G1 X90.054 Y99.065 E.01658
G1 X99.065 Y90.054 E.39384
G1 X99.065 Y89.518 E.01658
G1 X89.518 Y99.065 E.41729
G1 X88.982 Y99.065 E.01658
G1 X99.065 Y88.982 E.44074
G1 X99.065 Y88.445 E.01658
G1 X88.445 Y99.065 E.46418
G1 X87.909 Y99.065 E.01658
G1 X99.065 Y87.909 E.48763
G1 X99.065 Y87.372 E.01658
G1 X87.372 Y99.065 E.51108
G1 X86.836 Y99.065 E.01658
G1 X99.065 Y86.836 E.53452
G1 X99.065 Y86.3 E.01658
G1 X86.3 Y99.065 E.55797
G1 X85.763 Y99.065 E.01658
G1 X99.065 Y85.763 E.58142
G1 X99.065 Y85.227 E.01658
G1 X85.227 Y99.065 E.60487
G1 X84.69 Y99.065 E.01658
G1 X99.065 Y84.69 E.62831
G1 X99.065 Y84.154 E.01658
G1 X84.154 Y99.065 E.65176
G1 X83.618 Y99.065 E.01658
G1 X99.065 Y83.618 E.67521
G1 X99.065 Y83.081 E.01658
G1 X83.081 Y99.065 E.69865
G1 X82.545 Y99.065 E.01658
G1 X99.065 Y82.545 E.7221
G1 X99.065 Y82.008 E.01658
G1 X82.008 Y99.065 E.74555
G1 X81.472 Y99.065 E.01658
G1 X99.065 Y81.472 E.76899
G1 X99.065 Y80.935 E.01658
G1 X80.935 Y99.065 E.79244
G1 X80.935 Y98.528 E.01657
G1 X98.528 Y80.935 E.76901
G1 X97.992 Y80.935 E.01658
G1 X80.935 Y97.992 E.74556
G1 X80.935 Y97.456 E.01658
G1 X97.456 Y80.935 E.72211
G1 X96.919 Y80.935 E.01658
G1 X80.935 Y96.919 E.69867
G1 X80.935 Y96.383 E.01658
G1 X96.383 Y80.935 E.67522
G1 X95.846 Y80.935 E.01658
G1 X80.935 Y95.846 E.65177
G1 X80.935 Y95.31 E.01658
G1 X95.31 Y80.935 E.62833
M73 P94 R0
G1 X94.774 Y80.935 E.01658
G1 X80.935 Y94.774 E.60488
G1 X80.935 Y94.237 E.01658
G1 X94.237 Y80.935 E.58143
G1 X93.701 Y80.935 E.01658
G1 X80.935 Y93.701 E.55799
G1 X80.935 Y93.164 E.01658
G1 X93.164 Y80.935 E.53454
G1 X92.628 Y80.935 E.01658
G1 X80.935 Y92.628 E.51109
G1 X80.935 Y92.092 E.01658
G1 X92.092 Y80.935 E.48765
G1 X91.555 Y80.935 E.01658
G1 X80.935 Y91.555 E.4642
G1 X80.935 Y91.019 E.01658
G1 X91.019 Y80.935 E.44075
G1 X90.482 Y80.935 E.01658
G1 X80.935 Y90.482 E.4173
G1 X80.935 Y89.946 E.01658
G1 X89.946 Y80.935 E.39386
G1 X89.409 Y80.935 E.01658
G1 X80.935 Y89.409 E.37041
G1 X80.935 Y88.873 E.01658
G1 X88.873 Y80.935 E.34696
G1 X88.337 Y80.935 E.01658
G1 X80.935 Y88.337 E.32352
G1 X80.935 Y87.8 E.01658
G1 X87.8 Y80.935 E.30007
G1 X87.264 Y80.935 E.01658
G1 X80.935 Y87.264 E.27662
G1 X80.935 Y86.727 E.01658
G1 X86.727 Y80.935 E.25318
G1 X86.191 Y80.935 E.01658
G1 X80.935 Y86.191 E.22973
G1 X80.935 Y85.655 E.01658
G1 X85.655 Y80.935 E.20628
G1 X85.118 Y80.935 E.01658
G1 X80.935 Y85.118 E.18283
G1 X80.935 Y84.582 E.01658
G1 X84.582 Y80.935 E.15939
G1 X84.045 Y80.935 E.01658
G1 X80.935 Y84.045 E.13594
G1 X80.935 Y83.509 E.01658
G1 X83.509 Y80.935 E.11249
G1 X82.973 Y80.935 E.01658
G1 X80.935 Y82.973 E.08905
M73 P95 R0
G1 X80.935 Y82.436 E.01658
G1 X82.436 Y80.935 E.0656
G1 X81.9 Y80.935 E.01658
G1 X80.935 Y81.9 E.04215
G1 X80.935 Y81.363 E.01658
G1 X81.533 Y80.766 E.02612
; CHANGE_LAYER
; Z_HEIGHT: 19.8
; LAYER_HEIGHT: 0.199999
; WIPE_START
G1 F15000
G1 X80.935 Y81.363 E-.32117
G1 X80.935 Y81.9 E-.20384
G1 X81.373 Y81.462 E-.235
; WIPE_END
G1 E-.04 F1800
; layer num/total_layer_count: 99/100
; update layer progress
M73 L99
M991 S0 P98 ;notify layer change
; OBJECT_ID: 15
M204 S10000
G17
G3 Z20 I-.858 J.863 P1  F42000
G1 X99.398 Y99.398 Z20
G1 Z19.8
G1 E.8 F1800
; FEATURE: Inner wall
; LINE_WIDTH: 0.45
G1 F12428
M204 S6000
G1 X80.602 Y99.398 E.62349
G1 X80.602 Y80.602 E.62349
G1 X99.398 Y80.602 E.62349
G1 X99.398 Y99.338 E.6215
M204 S250
G1 X99.79 Y99.79 F42000
; FEATURE: Outer wall
; LINE_WIDTH: 0.42
G1 F12000
M204 S5000
G1 X80.21 Y99.79 E.60164
G1 X80.21 Y80.21 E.60164
G1 X99.79 Y80.21 E.60164
G1 X99.79 Y99.73 E.5998
; WIPE_START
M204 S6000
G1 X97.79 Y99.736 E-.76
; WIPE_END
G1 E-.04 F1800
M204 S10000
G17
G3 Z20.2 I1.217 J0 P1  F42000
;===================== date: 20250206 =====================

; don't support timelapse gcode in spiral_mode and by object sequence for I3 structure printer
; SKIPPABLE_START
; SKIPTYPE: timelapse
M622.1 S1 ; for prev firmware, default turned on
M1002 judge_flag timelapse_record_flag
M622 J1
G92 E0
G1 Z20.2
G1 X0 Y90 F18000 ; move to safe pos
G1 X-13.0 F3000 ; move to safe pos
M400
M1004 S5 P1  ; external shutter
M400 P300
M971 S11 C11 O0
G92 E0
G1 X0 F18000
M623

; SKIPTYPE: head_wrap_detect
M622.1 S1
M1002 judge_flag g39_3rd_layer_detect_flag
M622 J1
    ; enable nozzle clog detect at 3rd layer
    


    M622.1 S1
    M1002 judge_flag g39_detection_flag
    M622 J1
      
        M622.1 S0
        M1002 judge_flag g39_mass_exceed_flag
        M622 J1
        
            G392 S0
            M400
            G90
            M83
            M204 S5000
            G0 Z20.2 F4000
            G39.3 S1
            G0 Z20.2 F4000
            G392 S0
          
        M623
    
    M623
M623
; SKIPPABLE_END




G1 X80.766 Y98.467 F42000
G1 Z19.8
G1 E.8 F1800
; FEATURE: Internal solid infill
; LINE_WIDTH: 0.42222
G1 F12428
M204 S6000
G1 X81.363 Y99.065 E.02612
G1 X81.9 Y99.065 E.01658
G1 X80.935 Y98.1 E.04215
G1 X80.935 Y97.564 E.01658
G1 X82.436 Y99.065 E.0656
G1 X82.973 Y99.065 E.01658
G1 X80.935 Y97.027 E.08905
G1 X80.935 Y96.491 E.01658
G1 X83.509 Y99.065 E.11249
G1 X84.045 Y99.065 E.01658
G1 X80.935 Y95.955 E.13594
G1 X80.935 Y95.418 E.01658
G1 X84.582 Y99.065 E.15939
G1 X85.118 Y99.065 E.01658
G1 X80.935 Y94.882 E.18284
G1 X80.935 Y94.345 E.01658
G1 X85.655 Y99.065 E.20628
G1 X86.191 Y99.065 E.01658
G1 X80.935 Y93.809 E.22973
G1 X80.935 Y93.273 E.01658
G1 X86.727 Y99.065 E.25318
G1 X87.264 Y99.065 E.01658
G1 X80.935 Y92.736 E.27662
G1 X80.935 Y92.2 E.01658
G1 X87.8 Y99.065 E.30007
G1 X88.337 Y99.065 E.01658
G1 X80.935 Y91.663 E.32352
G1 X80.935 Y91.127 E.01658
G1 X88.873 Y99.065 E.34696
G1 X89.409 Y99.065 E.01658
G1 X80.935 Y90.591 E.37041
G1 X80.935 Y90.054 E.01658
G1 X89.946 Y99.065 E.39386
G1 X90.482 Y99.065 E.01658
G1 X80.935 Y89.518 E.4173
G1 X80.935 Y88.981 E.01658
G1 X91.019 Y99.065 E.44075
G1 X91.555 Y99.065 E.01658
G1 X80.935 Y88.445 E.4642
G1 X80.935 Y87.909 E.01658
G1 X92.092 Y99.065 E.48764
G1 X92.628 Y99.065 E.01658
G1 X80.935 Y87.372 E.51109
G1 X80.935 Y86.836 E.01658
G1 X93.164 Y99.065 E.53454
G1 X93.701 Y99.065 E.01658
G1 X80.935 Y86.299 E.55799
G1 X80.935 Y85.763 E.01658
G1 X94.237 Y99.065 E.58143
G1 X94.774 Y99.065 E.01658
G1 X80.935 Y85.226 E.60488
G1 X80.935 Y84.69 E.01658
G1 X95.31 Y99.065 E.62833
G1 X95.846 Y99.065 E.01658
G1 X80.935 Y84.154 E.65177
G1 X80.935 Y83.617 E.01658
G1 X96.383 Y99.065 E.67522
G1 X96.919 Y99.065 E.01658
G1 X80.935 Y83.081 E.69867
G1 X80.935 Y82.544 E.01658
G1 X97.456 Y99.065 E.72211
G1 X97.992 Y99.065 E.01658
G1 X80.935 Y82.008 E.74556
G1 X80.935 Y81.472 E.01658
G1 X98.528 Y99.065 E.76901
G1 X99.065 Y99.065 E.01657
G1 X80.936 Y80.935 E.79244
G1 X81.472 Y80.935 E.01658
G1 X99.065 Y98.528 E.76899
G1 X99.065 Y97.992 E.01658
G1 X82.008 Y80.935 E.74555
G1 X82.545 Y80.935 E.01658
G1 X99.065 Y97.455 E.7221
G1 X99.065 Y96.919 E.01658
G1 X83.081 Y80.935 E.69865
G1 X83.618 Y80.935 E.01658
G1 X99.065 Y96.382 E.67521
G1 X99.065 Y95.846 E.01658
G1 X84.154 Y80.935 E.65176
G1 X84.69 Y80.935 E.01658
G1 X99.065 Y95.31 E.62831
G1 X99.065 Y94.773 E.01658
G1 X85.227 Y80.935 E.60486
G1 X85.763 Y80.935 E.01658
G1 X99.065 Y94.237 E.58142
G1 X99.065 Y93.7 E.01658
G1 X86.3 Y80.935 E.55797
G1 X86.836 Y80.935 E.01658
G1 X99.065 Y93.164 E.53452
G1 X99.065 Y92.628 E.01658
G1 X87.372 Y80.935 E.51108
G1 X87.909 Y80.935 E.01658
G1 X99.065 Y92.091 E.48763
G1 X99.065 Y91.555 E.01658
G1 X88.445 Y80.935 E.46418
G1 X88.982 Y80.935 E.01658
G1 X99.065 Y91.018 E.44074
G1 X99.065 Y90.482 E.01658
G1 X89.518 Y80.935 E.41729
G1 X90.054 Y80.935 E.01658
G1 X99.065 Y89.946 E.39384
G1 X99.065 Y89.409 E.01658
G1 X90.591 Y80.935 E.3704
G1 X91.127 Y80.935 E.01658
G1 X99.065 Y88.873 E.34695
G1 X99.065 Y88.336 E.01658
G1 X91.664 Y80.935 E.3235
G1 X92.2 Y80.935 E.01658
G1 X99.065 Y87.8 E.30006
G1 X99.065 Y87.263 E.01658
G1 X92.737 Y80.935 E.27661
G1 X93.273 Y80.935 E.01658
G1 X99.065 Y86.727 E.25316
G1 X99.065 Y86.191 E.01658
G1 X93.809 Y80.935 E.22971
G1 X94.346 Y80.935 E.01658
G1 X99.065 Y85.654 E.20627
G1 X99.065 Y85.118 E.01658
G1 X94.882 Y80.935 E.18282
G1 X95.419 Y80.935 E.01658
G1 X99.065 Y84.581 E.15937
G1 X99.065 Y84.045 E.01658
G1 X95.955 Y80.935 E.13593
G1 X96.491 Y80.935 E.01658
G1 X99.065 Y83.509 E.11248
G1 X99.065 Y82.972 E.01658
G1 X97.028 Y80.935 E.08903
G1 X97.564 Y80.935 E.01658
G1 X99.065 Y82.436 E.06559
G1 X99.065 Y81.899 E.01658
G1 X98.101 Y80.935 E.04214
G1 X98.637 Y80.935 E.01658
G1 X99.234 Y81.533 E.02611
; CHANGE_LAYER
; Z_HEIGHT: 20
; LAYER_HEIGHT: 0.200001
; WIPE_START
G1 F15000
G1 X98.637 Y80.935 E-.321
G1 X98.101 Y80.935 E-.20384
G1 X98.538 Y81.373 E-.23517
; WIPE_END
G1 E-.04 F1800
; layer num/total_layer_count: 100/100
; update layer progress
M73 L100
M991 S0 P99 ;notify layer change
; OBJECT_ID: 15
M204 S10000
G17
G3 Z20.2 I-1.214 J.083 P1  F42000
G1 X99.79 Y99.79 Z20.2
G1 Z20
G1 E.8 F1800
; FEATURE: Outer wall
; LINE_WIDTH: 0.42
G1 F12000
M204 S5000
G1 X80.21 Y99.79 E.60164
G1 X80.21 Y80.21 E.60164
M73 P96 R0
G1 X99.79 Y80.21 E.60164
G1 X99.79 Y99.73 E.5998
; WIPE_START
M204 S6000
G1 X97.79 Y99.736 E-.76
; WIPE_END
G1 E-.04 F1800
M204 S10000
G17
G3 Z20.4 I1.217 J0 P1  F42000
;===================== date: 20250206 =====================

; don't support timelapse gcode in spiral_mode and by object sequence for I3 structure printer
; SKIPPABLE_START
; SKIPTYPE: timelapse
M622.1 S1 ; for prev firmware, default turned on
M1002 judge_flag timelapse_record_flag
M622 J1
G92 E0
G1 Z20.4
G1 X0 Y90 F18000 ; move to safe pos
G1 X-13.0 F3000 ; move to safe pos
M400
M1004 S5 P1  ; external shutter
M400 P300
M971 S11 C11 O0
G92 E0
G1 X0 F18000
M623

; SKIPTYPE: head_wrap_detect
M622.1 S1
M1002 judge_flag g39_3rd_layer_detect_flag
M622 J1
    ; enable nozzle clog detect at 3rd layer
    


    M622.1 S1
    M1002 judge_flag g39_detection_flag
    M622 J1
      
        M622.1 S0
        M1002 judge_flag g39_mass_exceed_flag
        M622 J1
        
            G392 S0
            M400
            G90
            M83
            M204 S5000
            G0 Z20.4 F4000
            G39.3 S1
            G0 Z20.4 F4000
            G392 S0
          
        M623
    
    M623
M623
; SKIPPABLE_END




G1 X99.583 Y98.815 F42000
G1 Z20
G1 E.8 F1800
; FEATURE: Top surface
G1 F12000
M204 S2000
G1 X98.815 Y99.583 E.03337
G1 X98.281 Y99.583
G1 X99.583 Y98.281 E.05654
G1 X99.583 Y97.748
G1 X97.748 Y99.583 E.07972
G1 X97.215 Y99.583
G1 X99.583 Y97.215 E.10289
G1 X99.583 Y96.682
G1 X96.682 Y99.583 E.12606
G1 X96.148 Y99.583
G1 X99.583 Y96.148 E.14923
G1 X99.583 Y95.615
G1 X95.615 Y99.583 E.17241
G1 X95.082 Y99.583
G1 X99.583 Y95.082 E.19558
G1 X99.583 Y94.549
G1 X94.549 Y99.583 E.21875
G1 X94.015 Y99.583
G1 X99.583 Y94.015 E.24193
G1 X99.583 Y93.482
G1 X93.482 Y99.583 E.2651
G1 X92.949 Y99.583
G1 X99.583 Y92.949 E.28827
G1 X99.583 Y92.416
G1 X92.416 Y99.583 E.31144
G1 X91.882 Y99.583
G1 X99.583 Y91.882 E.33462
G1 X99.583 Y91.349
G1 X91.349 Y99.583 E.35779
G1 X90.816 Y99.583
G1 X99.583 Y90.816 E.38096
G1 X99.583 Y90.283
G1 X90.283 Y99.583 E.40413
G1 X89.749 Y99.583
G1 X99.583 Y89.749 E.42731
G1 X99.583 Y89.216
G1 X89.216 Y99.583 E.45048
G1 X88.683 Y99.583
G1 X99.583 Y88.683 E.47365
G1 X99.583 Y88.15
G1 X88.15 Y99.583 E.49682
G1 X87.616 Y99.583
G1 X99.583 Y87.616 E.52
G1 X99.583 Y87.083
G1 X87.083 Y99.583 E.54317
G1 X86.55 Y99.583
G1 X99.583 Y86.55 E.56634
G1 X99.583 Y86.017
G1 X86.017 Y99.583 E.58951
G1 X85.483 Y99.583
G1 X99.583 Y85.483 E.61269
G1 X99.583 Y84.95
G1 X84.95 Y99.583 E.63586
G1 X84.417 Y99.583
G1 X99.583 Y84.417 E.65903
G1 X99.583 Y83.883
G1 X83.883 Y99.583 E.6822
G1 X83.35 Y99.583
G1 X99.583 Y83.35 E.70538
G1 X99.583 Y82.817
G1 X82.817 Y99.583 E.72855
G1 X82.284 Y99.583
G1 X99.583 Y82.284 E.75172
G1 X99.583 Y81.75
G1 X81.75 Y99.583 E.77489
G1 X81.217 Y99.583
G1 X99.583 Y81.217 E.79807
G1 X99.583 Y80.684
G1 X80.684 Y99.583 E.82124
G1 X80.417 Y99.316
G1 X99.316 Y80.417 E.82123
G1 X98.783 Y80.417
G1 X80.417 Y98.783 E.79806
G1 X80.417 Y98.249
G1 X98.249 Y80.417 E.77489
G1 X97.716 Y80.417
G1 X80.417 Y97.716 E.75172
G1 X80.417 Y97.183
G1 X97.183 Y80.417 E.72854
G1 X96.65 Y80.417
G1 X80.417 Y96.65 E.70537
G1 X80.417 Y96.116
G1 X96.116 Y80.417 E.6822
G1 X95.583 Y80.417
G1 X80.417 Y95.583 E.65902
G1 X80.417 Y95.05
G1 X95.05 Y80.417 E.63585
G1 X94.517 Y80.417
G1 X80.417 Y94.517 E.61268
G1 X80.417 Y93.983
G1 X93.983 Y80.417 E.58951
G1 X93.45 Y80.417
G1 X80.417 Y93.45 E.56633
G1 X80.417 Y92.917
G1 X92.917 Y80.417 E.54316
G1 X92.384 Y80.417
G1 X80.417 Y92.384 E.51999
G1 X80.417 Y91.85
G1 X91.85 Y80.417 E.49682
G1 X91.317 Y80.417
G1 X80.417 Y91.317 E.47364
G1 X80.417 Y90.784
G1 X90.784 Y80.417 E.45047
G1 X90.251 Y80.417
G1 X80.417 Y90.251 E.4273
G1 X80.417 Y89.717
G1 X89.717 Y80.417 E.40413
G1 X89.184 Y80.417
G1 X80.417 Y89.184 E.38095
G1 X80.417 Y88.651
G1 X88.651 Y80.417 E.35778
G1 X88.118 Y80.417
G1 X80.417 Y88.118 E.33461
G1 X80.417 Y87.584
G1 X87.584 Y80.417 E.31144
G1 X87.051 Y80.417
G1 X80.417 Y87.051 E.28826
G1 X80.417 Y86.518
G1 X86.518 Y80.417 E.26509
G1 X85.984 Y80.417
G1 X80.417 Y85.984 E.24192
G1 X80.417 Y85.451
G1 X85.451 Y80.417 E.21875
G1 X84.918 Y80.417
G1 X80.417 Y84.918 E.19557
G1 X80.417 Y84.385
G1 X84.385 Y80.417 E.1724
G1 X83.851 Y80.417
G1 X80.417 Y83.851 E.14923
G1 X80.417 Y83.318
G1 X83.318 Y80.417 E.12605
G1 X82.785 Y80.417
G1 X80.417 Y82.785 E.10288
G1 X80.417 Y82.252
G1 X82.252 Y80.417 E.07971
G1 X81.718 Y80.417
G1 X80.417 Y81.718 E.05654
G1 X80.417 Y81.185
G1 X81.185 Y80.417 E.03336
; close powerlost recovery
M1003 S0
; WIPE_START
G1 F12000
M204 S6000
G1 X80.417 Y81.185 E-.41261
G1 X80.417 Y81.718 E-.20264
G1 X80.687 Y81.449 E-.14475
; WIPE_END
G1 E-.04 F1800
M204 S10000
G17
G3 Z20.4 I1.217 J0 P1  F42000
M106 S0
M981 S0 P20000 ; close spaghetti detector
; FEATURE: Custom
; MACHINE_END_GCODE_START
; filament end gcode 

;===== date: 20260513 =====================
;turn off nozzle clog detect
G392 S0

M400 ; wait for buffer to clear
G92 E0 ; zero the extruder
G90
G1 Z20.4 F900 ; lower z a little
G1 X0 Y90 F18000 ; move to safe pos
G1 X-13.0 F3000 ; move to safe pos

M1002 judge_flag timelapse_record_flag
M622 J1
M400 P100
M971 S11 C11 O0
M400 P100
M971 S11 C11 O0
M400 P100
M971 S11 C11 O0
M400 P100
M971 S11 C11 O0
M400 P100
M971 S11 C11 O0
M400 P100
M971 S11 C11 O0
M400 P100
M971 S11 C11 O0
M400 P100
M971 S11 C11 O0
M400 P100
M971 S11 C11 O0
M400 P100
M971 S11 C11 O0
M400 P100
M971 S11 C11 O0
M400 P100
M971 S11 C11 O0
M400 P100
M971 S11 C11 O0
M400 P100
M971 S11 C11 O0
M400 P100
M971 S11 C11 O0
M400 P100
M971 S11 C11 O0
M400 P100
M971 S11 C11 O0
M400 P100
M971 S11 C11 O0
M400 P100
M971 S11 C11 O0
M400 P100
M971 S11 C11 O0
M400 P100
M971 S11 C11 O0
M400 P100
M971 S11 C11 O0
M400 P100
M971 S11 C11 O0
M400 P100
M971 S11 C11 O0
M400 P100
M971 S11 C11 O0
M400 P100
M971 S11 C11 O0
M400 P100
M971 S11 C11 O0
M400 P100
M971 S11 C11 O0
M400 P100
M971 S11 C11 O0
M400 P100
M971 S11 C11 O0
M991 S0 P-1 ;end timelapse at safe pos
M623


M140 S0 ; turn off bed
M106 S0 ; turn off fan
M106 P2 S0 ; turn off remote part cooling fan
M106 P3 S0 ; turn off chamber cooling fan

;G1 X27 F15000 ; wipe

; pull back filament to AMS
M620 S255
G1 X181 F12000
T255
G1 X0 F18000
G1 X-13.0 F3000
G1 X0 F18000 ; wipe
M621 S255

M104 S0 ; turn off hotend

M400 ; wait all motion done
M17 S
M17 Z0.4 ; lower z motor current to reduce impact if there is something in the bottom

    G1 Z120 F600
    G1 Z118

M400 P100
M17 R ; restore z current

G90
G1 X-13 Y180 F3600

G91
G1 Z-1 F600
G90
M83

M220 S100  ; Reset feedrate magnitude
M201.2 K1.0 ; Reset acc magnitude
M73.2   R1.0 ;Reset left time magnitude
M1002 set_gcode_claim_speed_level : 0

;=====printer finish  sound=========
M17
M400 S1
M1006 S1
M1006 A0 B20 L100 C37 D20 M100 E42 F20 N100
M1006 A0 B10 L100 C44 D10 M100 E44 F10 N100
M1006 A0 B10 L100 C46 D10 M100 E46 F10 N100
M1006 A44 B20 L100 C39 D20 M100 E48 F20 N100
M1006 A0 B10 L100 C44 D10 M100 E44 F10 N100
M1006 A0 B10 L100 C0 D10 M100 E0 F10 N100
M1006 A0 B10 L100 C39 D10 M100 E39 F10 N100
M1006 A0 B10 L100 C0 D10 M100 E0 F10 N100
M1006 A0 B10 L100 C44 D10 M100 E44 F10 N100
M1006 A0 B10 L100 C0 D10 M100 E0 F10 N100
M1006 A0 B10 L100 C39 D10 M100 E39 F10 N100
M1006 A0 B10 L100 C0 D10 M100 E0 F10 N100
M1006 A44 B10 L100 C0 D10 M100 E48 F10 N100
M1006 A0 B10 L100 C0 D10 M100 E0 F10 N100
M1006 A44 B20 L100 C41 D20 M100 E49 F20 N100
M1006 A0 B20 L100 C0 D20 M100 E0 F20 N100
M1006 A0 B20 L100 C37 D20 M100 E37 F20 N100
M1006 W
;=====printer finish  sound=========
M400 S1
M18 X Y Z
M73 P100 R0
; EXECUTABLE_BLOCK_END

