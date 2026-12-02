//! `RawDevelopWords`: the RAW Develop workspace's words, and the labels of its panel, mixer and scope components.
//!
//! Naming rule for the component labels: a slider's field is named after the `RawDevelopSettings` field it edits;
//! section titles are `section_*`, Color Mixer tabs `mixer_*` and bands `band_*`, grading wheels `wheel_*`.

craft_ui::words! {
    /// The RAW Develop workspace's words, English by default (Photoshop's Camera Raw names). OK and Cancel are the
    /// dialog's common words.
    #[non_exhaustive]
    pub struct RawDevelopWords {
        /// The title's name while a raw is being opened.
        name: "rawDevelop.name" = "RAW Develop";
        /// The title's name of the filter.
        name_filter: "rawDevelop.nameFilter" = "RAW Develop Filter";
        /// The footer's Open button.
        open: "rawDevelop.open" = "Open";
        /// The footer's Done button.
        done: "rawDevelop.done" = "Done";
        /// The footer's Save Settings button.
        save_settings: "rawDevelop.saveSettings" = "Save Settings…";
        /// The footer's Load Settings button.
        load_settings: "rawDevelop.loadSettings" = "Load Settings…";
        /// The Before view's name and its history step's name.
        before: "rawDevelop.before" = "Before";
        /// The accessible name of the side column.
        settings: "rawDevelop.settings" = "Settings";
        /// The history step of Auto and the Auto button.
        auto: "rawDevelop.auto" = "Auto";
        /// The history step of Load Settings.
        load_step: "rawDevelop.loadStep" = "Load Settings";
        /// The accessible name of the filmstrip.
        filmstrip: "rawDevelop.filmstrip" = "Raw files";
        /// The tip of the edited dot on a filmstrip tile.
        edited: "rawDevelop.edited" = "Edited";
        /// The accessible name of the clipping overlay.
        clipping: "rawDevelop.clipping" = "Clipping";
        /// The accessible name of the color sampler marks and of the Color Sampler tool's readouts.
        samplers: "rawDevelop.samplers" = "Color samplers";
        /// The accessible name of the scope.
        scope: "rawDevelop.scope" = "Scope";
        /// The note under the canvas; `{n}` the milliseconds the develop took.
        preview_ms: template "rawDevelop.previewMs" = "Preview {n} ms";
        /// The note under the canvas; `{n}` the milliseconds, `{backend}` what developed it.
        preview_ms_backend: template "rawDevelop.previewMsBackend" = "Preview {n} ms, {backend}";
        /// A color sampler's readout; `{n}` its number, `{r}`, `{g}`, `{b}` the 8-bit channels.
        sampler_readout: template "rawDevelop.samplerReadout" = "#{n}  R {r}  G {g}  B {b}";
        /// A color sampler's Lab readout; `{n}` its number, `{l}`, `{a}`, `{b}` the Lab values.
        sampler_readout_lab: template "rawDevelop.samplerReadoutLab" = "#{n}  L {l}  a {a}  b {b}";
        /// The Float action of the scope strip.
        float: "rawDevelop.float" = "Float";
        /// The Dock action of the floating scope.
        dock: "rawDevelop.dock" = "Dock";
        /// The White Balance select's name and the history step it and the White Balance tool make.
        white_balance: "rawDevelop.whiteBalance" = "White Balance";
        /// The White Balance select's entry for the camera's own balance.
        white_as_shot: "rawDevelop.whiteAsShot" = "As Shot";
        /// The White Balance select's entry that reads the balance off the picture.
        white_auto: "rawDevelop.whiteAuto" = "Auto";
        /// The White Balance select's entry while Temperature or Tint is moved.
        white_custom: "rawDevelop.whiteCustom" = "Custom";
        /// The button that takes the White Balance tool: click something that should be grey.
        white_picker: "rawDevelop.whitePicker" = "Pick Neutral";
        /// The status when the White Balance tool or Auto finds no colour to read (clipped or black there).
        white_unreadable: "rawDevelop.whiteUnreadable" = "No white balance there: the picture is clipped or too dark";
        /// The footer's Copy Settings button: keeps the shown raw's settings to paste.
        copy_settings: "rawDevelop.copySettings" = "Copy Settings";
        /// The footer's Paste Settings button and its history step: the copied settings on the picked raws.
        paste_settings: "rawDevelop.pasteSettings" = "Paste Settings";
        /// The footer's Sync Settings button: the shown raw's settings on the other picked raws.
        sync_settings: "rawDevelop.syncSettings" = "Sync Settings";
        /// The footer's Select All button: every raw of the filmstrip picked.
        select_all: "rawDevelop.selectAll" = "Select All";
        /// The Presets section's title.
        section_presets: "rawDevelop.sectionPresets" = "Presets";
        /// The name field of a new preset.
        preset_name: "rawDevelop.presetName" = "Preset Name";
        /// The button that keeps the settings shown as a preset.
        save_preset: "rawDevelop.savePreset" = "Save Preset";
        /// A preset's delete button.
        delete_preset: "rawDevelop.deletePreset" = "Delete";
        /// The description of a preset's delete button.
        delete_preset_of: template "rawDevelop.deletePresetOf" = "Delete the preset {name}";
        /// The history step of applying a preset.
        apply_preset: "rawDevelop.applyPreset" = "Apply Preset";
        /// The before and after layout select.
        compare: "rawDevelop.compare" = "Before and After";
        /// The layout with the edited picture alone.
        compare_off: "rawDevelop.compareOff" = "Off";
        /// The layout with the two pictures side by side.
        compare_side_by_side: "rawDevelop.compareSideBySide" = "Side by Side";
        /// The layout with one picture split between before and after.
        compare_split: "rawDevelop.compareSplit" = "Split";
        /// The button that swaps the two sides.
        compare_swap: "rawDevelop.compareSwap" = "Swap";
        /// The Black and White section's title.
        section_black_and_white: "rawDevelop.sectionBlackAndWhite" = "Black and White";
        /// The switch that turns the picture grey.
        convert_to_grayscale: "rawDevelop.convertToGrayscale" = "Convert to Black and White";
        /// Turns on the drag on the picture that changes the bands of the colour pressed.
        drag_on_picture: "rawDevelop.dragOnPicture" = "Drag on Picture";
        /// The history step of a drag on the picture.
        targeted_step: "rawDevelop.targetedStep" = "Drag on Picture";
        /// Black and white's mix chosen from the picture.
        auto_mix: "rawDevelop.autoMix" = "Auto Mix";
        /// Auto Mix found no colour in the picture.
        auto_mix_unreadable: "rawDevelop.autoMixUnreadable" = "The picture has no colour to choose a mix from";
        /// A rated raw's tile, after its name.
        rated: template "rawDevelop.rated" = "Rated {n}";
        /// A rejected raw's tile, after its name, and the filter that shows only those.
        rejected: "rawDevelop.rejected" = "Rejected";
        /// A raw labelled red, after its tile's name.
        label_red: "rawDevelop.labelRed" = "Red Label";
        /// A raw labelled yellow.
        label_yellow: "rawDevelop.labelYellow" = "Yellow Label";
        /// A raw labelled green.
        label_green: "rawDevelop.labelGreen" = "Green Label";
        /// A raw labelled blue.
        label_blue: "rawDevelop.labelBlue" = "Blue Label";
        /// A raw labelled purple.
        label_purple: "rawDevelop.labelPurple" = "Purple Label";
        /// The filmstrip's filter by rating.
        rating_filter: "rawDevelop.ratingFilter" = "Show";
        /// The filter that shows every raw.
        filter_all: "rawDevelop.filterAll" = "All Raws";
        /// The filter that shows raws rated at least `n`.
        filter_at_least: template "rawDevelop.filterAtLeast" = "Rated {n} and Up";
        /// The filter that shows raws without a rating.
        filter_unrated: "rawDevelop.filterUnrated" = "Unrated";
        /// The Snapshots section's title.
        section_snapshots: "rawDevelop.sectionSnapshots" = "Snapshots";
        /// The name field of a new snapshot.
        snapshot_name: "rawDevelop.snapshotName" = "Snapshot Name";
        /// The button that keeps the settings shown as a snapshot.
        new_snapshot: "rawDevelop.newSnapshot" = "New Snapshot";
        /// The history step of going back to a snapshot.
        snapshot_step: "rawDevelop.snapshotStep" = "Snapshot";
        /// The settings column's rail: the panes beside it.
        rail: "rawDevelop.rail" = "Panes";
        /// The Edit pane: the develop sections.
        pane_edit: "rawDevelop.paneEdit" = "Edit";
        /// The black and white toggle in the Edit pane's header, short.
        black_and_white_short: "rawDevelop.blackAndWhiteShort" = "B&W";
        /// The Basic section: white balance, tone and presence.
        section_basic: "rawDevelop.sectionBasic" = "Basic";
        /// A section's Reset, by the section's title.
        reset_section: template "rawDevelop.resetSection" = "Reset {section}";
        /// A section's eye, on: leaves its settings out of the picture.
        hide_section: template "rawDevelop.hideSection" = "Hide {section} in the Picture";
        /// A section's eye, off: puts its settings back in the picture.
        show_section: template "rawDevelop.showSection" = "Show {section} in the Picture";
        /// The Color Mixer's select of what it shows.
        mixer_adjust: "rawDevelop.mixerAdjust" = "Adjust";
        /// The Color Mixer showing the bands' rows of one property.
        mixer_mode_bands: "rawDevelop.mixerModeBands" = "Hue, Saturation and Luminance";
        /// The Color Mixer showing one band's three rows.
        mixer_mode_color: "rawDevelop.mixerModeColor" = "One Color";
        /// The Color Mixer's tab of all three properties.
        mixer_all: "rawDevelop.mixerAll" = "All";
        /// The Crop section's title.
        section_crop: "rawDevelop.sectionCrop" = "Crop and Rotate";
        /// The Crop tool: a drag on the picture draws, sizes or moves the crop.
        crop_tool: "rawDevelop.cropTool" = "Crop Tool";
        /// The select of the aspect a crop takes.
        aspect: "rawDevelop.aspect" = "Aspect";
        /// The aspect select's prompt.
        aspect_pick: "rawDevelop.aspectPick" = "Choose an Aspect";
        /// The picture's own aspect.
        aspect_as_shot: "rawDevelop.aspectAsShot" = "As Shot";
        /// An aspect, width to height.
        aspect_ratio: template "rawDevelop.aspectRatio" = "{w} : {h}";
        /// Straighten: degrees the picture turns inside the frame.
        straighten: "rawDevelop.straighten" = "Straighten";
        /// A quarter turn counter-clockwise.
        turn_left: "rawDevelop.turnLeft" = "Rotate Left";
        /// A quarter turn clockwise.
        turn_right: "rawDevelop.turnRight" = "Rotate Right";
        /// No crop, no Straighten and no turns.
        reset_crop: "rawDevelop.resetCrop" = "Reset Crop";
        /// How the raw opens turned (the picture here is shown unturned).
        opens_turned: template "rawDevelop.opensTurned" = "Opens turned {degrees}° clockwise";
        /// The history step of a crop, a turn or Straighten.
        crop_step: "rawDevelop.cropStep" = "Crop";
        /// The Point Color section's title.
        section_point_color: "rawDevelop.sectionPointColor" = "Point Color";
        /// The Point Color picker: a click on the picture picks the colour to change.
        point_picker: "rawDevelop.pointPicker" = "Pick a Color";
        /// The select of the colours picked.
        point_samples: "rawDevelop.pointSamples" = "Color";
        /// One colour picked, by its number.
        point_sample: template "rawDevelop.pointSample" = "Color {n}";
        /// Deletes the colour picked.
        point_delete: "rawDevelop.pointDelete" = "Delete Color";
        /// The colour's hue shift.
        point_hue: "rawDevelop.pointHue" = "Hue Shift";
        /// The colour's saturation shift.
        point_saturation: "rawDevelop.pointSaturation" = "Saturation Shift";
        /// The colour's luminance shift.
        point_luminance: "rawDevelop.pointLuminance" = "Luminance Shift";
        /// How far the colours within the range spread apart or draw together.
        point_variance: "rawDevelop.pointVariance" = "Variance";
        /// How far from the colour the change reaches.
        point_range: "rawDevelop.pointRange" = "Range";
        /// The history step of picking a colour.
        point_step: "rawDevelop.pointStep" = "Point Color";
        /// The Point Color picker found no colour to pick, or every sample is taken.
        point_unreadable: "rawDevelop.pointUnreadable" = "No colour could be picked there, or eight colours are already picked";
        /// The Demosaic select's name.
        demosaic: "rawDevelop.demosaic" = "Demosaic";
        /// The AHD demosaic.
        demosaic_ahd: "rawDevelop.demosaicAhd" = "AHD";
        /// The MHC demosaic.
        demosaic_mhc: "rawDevelop.demosaicMhc" = "MHC";
        /// The bilinear demosaic.
        demosaic_bilinear: "rawDevelop.demosaicBilinear" = "Bilinear";
        /// The Light section's title.
        section_light: "rawDevelop.sectionLight" = "Light";
        /// The Color section's title.
        section_color: "rawDevelop.sectionColor" = "Color";
        /// The Effects section's title.
        section_effects: "rawDevelop.sectionEffects" = "Effects";
        /// The Curve section's title.
        section_curve: "rawDevelop.sectionCurve" = "Curve";
        /// The Color Mixer section's title.
        section_color_mixer: "rawDevelop.sectionColorMixer" = "Color Mixer";
        /// The Color Grading section's title.
        section_color_grading: "rawDevelop.sectionColorGrading" = "Color Grading";
        /// The Detail section's title.
        section_detail: "rawDevelop.sectionDetail" = "Detail";
        /// The Calibration section's title.
        section_calibration: "rawDevelop.sectionCalibration" = "Calibration";
        /// The temperature slider.
        temperature: "rawDevelop.temperature" = "Temperature";
        /// The tint slider.
        tint: "rawDevelop.tint" = "Tint";
        /// The exposure slider.
        exposure: "rawDevelop.exposure" = "Exposure";
        /// The contrast slider.
        contrast: "rawDevelop.contrast" = "Contrast";
        /// The highlights slider.
        highlights: "rawDevelop.highlights" = "Highlights";
        /// The shadows slider.
        shadows: "rawDevelop.shadows" = "Shadows";
        /// The whites slider.
        whites: "rawDevelop.whites" = "Whites";
        /// The blacks slider.
        blacks: "rawDevelop.blacks" = "Blacks";
        /// The texture slider.
        texture: "rawDevelop.texture" = "Texture";
        /// The clarity slider.
        clarity: "rawDevelop.clarity" = "Clarity";
        /// The dehaze slider.
        dehaze: "rawDevelop.dehaze" = "Dehaze";
        /// The vibrance slider.
        vibrance: "rawDevelop.vibrance" = "Vibrance";
        /// The saturation slider.
        saturation: "rawDevelop.saturation" = "Saturation";
        /// The curve highlights slider.
        curve_highlights: "rawDevelop.curveHighlights" = "Highlights";
        /// The curve lights slider.
        curve_lights: "rawDevelop.curveLights" = "Lights";
        /// The curve darks slider.
        curve_darks: "rawDevelop.curveDarks" = "Darks";
        /// The curve shadows slider.
        curve_shadows: "rawDevelop.curveShadows" = "Shadows";
        /// The curve's split between the shadows and darks regions.
        curve_shadow_split: "rawDevelop.curveShadowSplit" = "Shadow Split";
        /// The curve's split between the darks and lights regions.
        curve_midtone_split: "rawDevelop.curveMidtoneSplit" = "Midtone Split";
        /// The curve's split between the lights and highlights regions.
        curve_highlight_split: "rawDevelop.curveHighlightSplit" = "Highlight Split";
        /// The sharpen amount slider.
        sharpen_amount: "rawDevelop.sharpenAmount" = "Sharpening";
        /// The sharpen radius slider.
        sharpen_radius: "rawDevelop.sharpenRadius" = "Radius";
        /// The sharpen detail slider.
        sharpen_detail: "rawDevelop.sharpenDetail" = "Detail";
        /// The sharpen masking slider.
        sharpen_masking: "rawDevelop.sharpenMasking" = "Masking";
        /// The noise luminance slider.
        noise_luminance: "rawDevelop.noiseLuminance" = "Noise Reduction";
        /// The noise luminance detail slider.
        noise_luminance_detail: "rawDevelop.noiseLuminanceDetail" = "Luminance Detail";
        /// The noise color slider.
        noise_color: "rawDevelop.noiseColor" = "Color Noise Reduction";
        /// The noise color detail slider.
        noise_color_detail: "rawDevelop.noiseColorDetail" = "Color Detail";
        /// Luminance noise reduction's contrast.
        noise_luminance_contrast: "rawDevelop.noiseLuminanceContrast" = "Luminance Contrast";
        /// Colour noise reduction's smoothness.
        noise_color_smoothness: "rawDevelop.noiseColorSmoothness" = "Color Smoothness";
        /// The grain amount slider.
        grain_amount: "rawDevelop.grainAmount" = "Grain";
        /// The grain size slider.
        grain_size: "rawDevelop.grainSize" = "Grain Size";
        /// The grain roughness slider.
        grain_roughness: "rawDevelop.grainRoughness" = "Grain Roughness";
        /// The vignette amount slider.
        vignette_amount: "rawDevelop.vignetteAmount" = "Vignette";
        /// The vignette midpoint slider.
        vignette_midpoint: "rawDevelop.vignetteMidpoint" = "Midpoint";
        /// The vignette roundness slider.
        vignette_roundness: "rawDevelop.vignetteRoundness" = "Roundness";
        /// The vignette feather slider.
        vignette_feather: "rawDevelop.vignetteFeather" = "Feather";
        /// The vignette highlights slider.
        vignette_highlights: "rawDevelop.vignetteHighlights" = "Vignette Highlights";
        /// The vignette style select's name.
        vignette_style: "rawDevelop.vignetteStyle" = "Style";
        /// The highlight priority vignette style.
        highlight_priority: "rawDevelop.highlightPriority" = "Highlight Priority";
        /// The color priority vignette style.
        color_priority: "rawDevelop.colorPriority" = "Color Priority";
        /// The paint overlay vignette style.
        paint_overlay: "rawDevelop.paintOverlay" = "Paint Overlay";
        /// The Color Mixer's Hue tab.
        mixer_hue: "rawDevelop.mixerHue" = "Hue";
        /// The Color Mixer's Saturation tab.
        mixer_saturation: "rawDevelop.mixerSaturation" = "Saturation";
        /// The Color Mixer's Luminance tab.
        mixer_luminance: "rawDevelop.mixerLuminance" = "Luminance";
        /// The Reds band.
        band_reds: "rawDevelop.bandReds" = "Reds";
        /// The Oranges band.
        band_oranges: "rawDevelop.bandOranges" = "Oranges";
        /// The Yellows band.
        band_yellows: "rawDevelop.bandYellows" = "Yellows";
        /// The Greens band.
        band_greens: "rawDevelop.bandGreens" = "Greens";
        /// The Aquas band.
        band_aquas: "rawDevelop.bandAquas" = "Aquas";
        /// The Blues band.
        band_blues: "rawDevelop.bandBlues" = "Blues";
        /// The Purples band.
        band_purples: "rawDevelop.bandPurples" = "Purples";
        /// The Magentas band.
        band_magentas: "rawDevelop.bandMagentas" = "Magentas";
        /// The shadows grading wheel.
        wheel_shadows: "rawDevelop.wheelShadows" = "Shadows";
        /// The midtones grading wheel.
        wheel_midtones: "rawDevelop.wheelMidtones" = "Midtones";
        /// The highlights grading wheel.
        wheel_highlights: "rawDevelop.wheelHighlights" = "Highlights";
        /// The global grading wheel.
        wheel_global: "rawDevelop.wheelGlobal" = "Global";
        /// The grade blending slider.
        blending: "rawDevelop.blending" = "Blending";
        /// The grade balance slider.
        balance: "rawDevelop.balance" = "Balance";
        /// The calibration shadows tint slider.
        shadow_tint: "rawDevelop.shadowTint" = "Shadows Tint";
        /// The calibration hue sliders' name; `{primary}` is the primary.
        calibration_hue: template "rawDevelop.calibrationHue" = "{primary} Primary Hue";
        /// The calibration saturation sliders' name; `{primary}` is the primary.
        calibration_sat: template "rawDevelop.calibrationSat" = "{primary} Primary Saturation";
        /// The red primary.
        primary_red: "rawDevelop.primaryRed" = "Red";
        /// The green primary.
        primary_green: "rawDevelop.primaryGreen" = "Green";
        /// The blue primary.
        primary_blue: "rawDevelop.primaryBlue" = "Blue";
    }
}
