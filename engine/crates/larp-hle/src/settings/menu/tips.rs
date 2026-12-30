//! Hotwire: what a row's "?" says. Only the settings whose name does not explain itself have one:
//! plain words for someone who has not met it, then what it needs or costs where that helps.

use super::catalog::Item;
use super::controls::Id;

pub(super) struct Tip {
    pub text: &'static str,
    pub facts: &'static [(&'static str, &'static str)],
}

const fn say(text: &'static str) -> Option<Tip> {
    Some(Tip { text, facts: &[] })
}

const fn with(text: &'static str, facts: &'static [(&'static str, &'static str)]) -> Option<Tip> {
    Some(Tip { text, facts })
}

pub(super) fn tip(item: Item) -> Option<Tip> {
    match item {
        Item::Control(id) => control(id),
        Item::Option(key) => option(key),
        Item::Pad(_) => None,
    }
}

fn control(id: Id) -> Option<Tip> {
    match id {
        Id::Picture => with(
            "Sets several detail settings at once. Console is the Xbox Series X look. Sharp keeps textures crisper. Pro \
             adds better reflections, shadows and lighting.",
            &[("Sharp needs", "12 GB of video memory"), ("Pro costs", "Some frame rate")],
        ),
        Id::VSync => with(
            "Without it, a fast camera turn can show a line across the picture where two frames meet. This makes each \
             frame wait for the screen, so the line never shows.",
            &[("Costs", "A little input delay")],
        ),
        Id::Tearing => with(
            "Shows each frame the moment it is ready instead of waiting for the screen. The game reacts faster, but you \
             may see lines across the picture. G-Sync and FreeSync screens use this without the lines.",
            &[("Off when", "V-Sync is on")],
        ),
        Id::SprintMode => say(
            "What the Auto-sprint key does for you while you move: tap the sprint button, hold it, click the stick or \
             hold the stick. Match what your controller layout in the game uses.",
        ),
        Id::NativeActions => say(
            "The Xbox pad has few buttons, so the game puts several actions on one. This splits them up, so headlights, \
             diving and quick throw each get a key of their own.",
        ),
        Id::AutoPadLayout => say(
            "The game's own settings let you change the controller layout. This reads that choice and moves the keyboard \
             with it, so every key still does what it says.",
        ),
        Id::PromptStyle => with(
            "The little button pictures in on-screen hints. Auto shows keys while you use the keyboard and buttons while \
             you use a controller.",
            &[("Applies", "After a restart")],
        ),
        Id::VehicleAutoCenter => say(
            "Whether the camera swings back behind the car by itself after you look around. Auto waits a moment first. \
             Original is how the console game does it.",
        ),
        Id::GasRamp => with(
            "A key is either up or down, so W floors the gas at once. This eases it in over the time you pick, for \
             fewer burnouts. A quick tap stays a light tap.",
            &[("Off", "Full gas at once")],
        ),
        Id::AircraftBumperYaw => say(
            "Yaw turns an aircraft's nose left and right without banking. This puts it on the shoulder buttons, as older \
             PC games have it, and moves the weapon wheel and fire to other buttons.",
        ),
        Id::AircraftTenkeyless => with(
            "For keyboards without a number pad: the keys that look around pitch and roll the aircraft instead.",
            &[("Needs", "Aircraft bumper yaw")],
        ),
        _ => None,
    }
}

fn option(key: &str) -> Option<Tip> {
    match key {
        // Graphics
        "upscaler" => with(
            "The game draws a smaller picture and this rebuilds it at full size, for a much higher frame rate. DLSS looks \
             best on RTX cards. FSR and XeSS work on any card. TAAU is the game's own.",
            &[("DLSS needs", "An RTX card")],
        ),
        "upscaler_mode" => say(
            "How small the picture is before it is rebuilt. Quality stays closest to the real thing, Performance is \
             faster and softer. At 4K even Performance holds up well.",
        ),
        "upscaler_sharpener" => with(
            "The method that sharpens the rebuilt picture. RCAS and NIS are quick and even. CAS is gentler on parts that \
             are already sharp.",
            &[("CAS needs", "DLSS")],
        ),
        "ray_reconstruction" => with(
            "Ray-traced reflections and shadows start out grainy. This uses AI to clean them up, so reflections look \
             sharper and shimmer less.",
            &[("Needs", "An RTX card and DLSS"), ("Costs", "More video memory")],
        ),
        "raw_reflections" => with(
            "Hands Ray Reconstruction the reflections before the game blurs them, so more detail is left, most of all on \
             water.",
            &[("Needs", "Ray Reconstruction"), ("Costs", "Some frame rate")],
        ),
        "frame_generation" => with(
            "Draws extra frames between the real ones, so motion looks smoother. The game does not react any faster, so \
             it feels best when you already get 40 FPS or more.",
            &[("Needs", "DLSS, FSR or XeSS"), ("Costs", "A little input delay")],
        ),
        "frame_generator" => with(
            "Whose technology draws the extra frames. DLSS looks best where the card can run it.",
            &[("DLSS", "RTX 40 and 50"), ("FSR and XeSS", "Any card")],
        ),
        "reflex" => with(
            "Shortens the wait between moving your mouse or stick and seeing it on screen. Worth leaving on. Boost also \
             keeps the card at full speed.",
            &[("Needs", "An NVIDIA card"), ("Boost costs", "More power")],
        ),
        "anti_lag" => with(
            "AMD's answer to Reflex: shortens the wait between your input and the picture.",
            &[("Needs", "An AMD card"), ("Off with", "Frame generation")],
        ),
        "frame_warp" => with(
            "Just before a frame is shown, it is shifted to where you are aiming by now. Aiming feels quicker, but the \
             screen's edges can smear.",
            &[("Needs", "An RTX card and upscaling")],
        ),
        "frame_pacing" => with(
            "The same frame rate looks choppy when some frames come early and some late. This spaces them evenly.",
            &[("May add", "A little input delay")],
        ),
        "texture_sharpness" => with(
            "Upscaling can blur the fine grain of asphalt, cloth and brick. Sharp keeps it. Soft calms patterns that \
             flicker, such as fences.",
            &[("Applies", "After a restart")],
        ),
        "anisotropic_filtering" => with(
            "Roads and floors that stretch away from you turn blurry without this. It keeps them sharp into the distance.",
            &[("Costs", "Very little"), ("Applies", "After a restart")],
        ),
        "full_reflections" => with(
            "The console game draws reflections at a lower resolution. This draws them at full size.",
            &[("Costs", "Some frame rate"), ("Applies", "After a restart")],
        ),
        "color_filter" => say(
            "The game has a warm, yellow tint. Raise this to take it out and get whiter whites.",
        ),
        "vignette" => say("The soft shadow a camera lens leaves in the corners of a picture."),
        "rain_fix" => say(
            "On PC the rain can go missing while you roam. This puts it back, and leaves missions and cutscenes as they \
             were made.",
        ),
        // Experimental
        "neural_rendering" => with(
            "NVIDIA's newest and heaviest option: AI redraws the light and surfaces of the finished picture. It can look \
             lifelike, or change faces and materials in odd ways.",
            &[("Needs", "An RTX card, runtimes from Hotwire"), ("Costs", "A lot of frame rate and memory")],
        ),
        "neural_rendering_passes" => say("How many times the picture goes through the AI. Each pass costs its time again."),
        "neural_rendering_local_tone" => say(
            "Brightens dark spots and calms bright ones area by area, instead of the whole picture at once.",
        ),
        "neural_rendering_auto_mask" => say(
            "Lets the AI treat people and nearby things apart from the background, so faces keep their look.",
        ),
        "neural_rendering_preset" => say("Which version of the AI does the work. A is the full one, B is lighter and faster."),
        // Display
        "frame_rate" => say(
            "The most frames a second the game aims for. A limit your PC always reaches feels steadier than a higher one \
             it keeps missing.",
        ),
        "gamma" => say("How bright the dark parts are. Raise it for deeper shadows, lower it to see more in them."),
        "hdr" => with(
            "Brighter highlights and more colours, such as neon and sunsets, on a screen that can show them.",
            &[("Needs", "An HDR screen, HDR on in Windows")],
        ),
        "hdr_peak_brightness" => say(
            "The brightest your screen can go, from its specifications. Set too high, the sun and headlights turn into \
             flat white patches.",
        ),
        "hdr_black_level" => say("How dark black is. Raise it only if night scenes hide things you should see."),
        "hdr_paper_white" => say("How bright the HUD and menus are next to the game, measured in nits."),
        "first_person_fov" => say(
            "How much you see to the sides. Wider shows more and feels faster, but things look smaller.",
        ),
        "perf_alerts" => say(
            "The message that tells you what is lowering your frame rate, such as full video memory, and what to change.",
        ),
        "overlay_opacity" => say("How solid Hotwire's panels are over the game: this menu, the counter and messages."),
        "counter_detail" => say(
            "Frame time is how long each frame takes, lower is better. The 1% low is your frame rate in the worst \
             moments, which is what stutter feels like.",
        ),
        // Controller
        "left_stick_curve" | "right_stick_curve" => say(
            "How the stick turns movement into speed. Linear is even all the way. Quadratic is gentler near the middle, \
             for small, careful moves.",
        ),
        "controller_edge_left_fn" | "controller_edge_right_fn" => say(
            "The small button under the stick of a DualSense Edge.",
        ),
        // DualSense
        "controller_connection" => say(
            "Auto uses the cable while it is plugged in and Bluetooth otherwise. Set to USB, there are no fine vibrations or \
             speaker sounds without the cable.",
        ),
        "controller_haptics_boost" => say(
            "Haptics are the DualSense's fine vibrations. This makes them stronger than on PS5, up to about an Xbox pad's \
             rumble at Max.",
        ),
        "controller_trigger_strength" => say(
            "The DualSense's triggers can push back at your fingers, as a real trigger or pedal does. This sets how hard, \
             for all of them.",
        ),
        "controller_trigger_aim" | "controller_trigger_shoot" | "controller_trigger_brake" | "controller_trigger_gas" => {
            say("The push-back for this one action. Left alone, it goes with Trigger strength.")
        }
        "controller_trigger_stiffness" => say("A steady push-back on both triggers all the time, on top of what the game does. Uses more battery."),
        "controller_speaker" => say("Plays the phone, GPS and police radio from the little speaker in the controller, your normal speakers, or both."),
        "controller_cop_scanner" => say("Police radio chatter from the controller's speaker while you are wanted."),
        "controller_light_bar" => say(
            "The glowing strips beside the touchpad flash red and blue while the police chase you. Off keeps your own \
             colour on all the time.",
        ),
        "controller_wanted_stars" => say("Shows your wanted level on the controller's small player lights."),
        "controller_touchpad" => say("On the map, one finger moves it and two zoom it. While you play, a swipe can press a button of your choice, below."),
        // Advanced
        "scaling_mode" => say(
            "How much of the full picture the game draws before its own upscaler fills in the rest. 1/1 is all of it.",
        ),
        "taa" => say(
            "Smooths the stair-steps on edges by mixing in earlier frames. Without it, edges shimmer. With it, things that \
             move fast can leave a faint trail.",
        ),
        "motion_blur_limit" => say("The longest a blur can stretch, so a fast turn doesn't smear the whole screen."),
        "frame_warp_reach" => say("How far Reflex Frame Warp may shift a frame. Further feels quicker and shows more at the edges."),
        "sync_interval" => say(
            "2 shows each frame for two refreshes of the screen: 60 Hz becomes 30 FPS. Leave it unless you know you need it.",
        ),
        "local_shadow_quality" => say("Shadows from street lamps, headlights and lights indoors."),
        "rt_directional_shadows" => with(
            "Traces the sun's light for real instead of guessing at its shadows, so they go soft with distance.",
            &[("Costs", "Frame rate")],
        ),
        "rt_local_shadows" => with(
            "Traces the light of street lamps, headlights and lights indoors for real, so their shadows go soft with distance.",
            &[("Costs", "Frame rate, most at night")],
        ),
        "shadow_smoothing" => with(
            "Evens out the grain at the edges of ray-traced lamp shadows.",
            &[("Needs", "Ray-traced local shadows, Medium up"), ("Costs", "Some frame rate at night")],
        ),
        "rt_lod_light_shadows" => say("Gives lights that are far away ray-traced shadows, too."),
        "rt_dynamic_shadows" => say("Ray-traced shadows for things that move: people, cars, doors."),
        "bvh_quality" => say(
            "Ray tracing uses a simple copy of the world to bounce light around. A more detailed copy gives truer \
             reflections and shadows.",
        ),
        "directional_screen_space_shadow_quality" => say(
            "Small contact shadows, such as under a car's trim, worked out from the picture itself.",
        ),
        "world_height_shadow_quality" => say("Shadows that hills and large ground shapes cast on the land around them."),
        "shadow_alpha_shadow_quality" => say("Shadows of things you can partly see through, such as fences, leaves and nets."),
        "shadow_alpha_tinted_shadows" => say("Light through coloured glass or cloth keeps its colour where it lands."),
        "global_illumination_quality" => say(
            "Sunlight bounces off roads and walls and brightens the shade around them. Higher makes shaded streets and \
             rooms look more natural.",
        ),
        "volumetrics_quality" => say("Fog, haze and the beams of light you see through dust and smoke."),
        "volumetrics_lighting_quality" => say("How well headlights, neon and the sun light up the fog around them."),
        "volumetrics_raymarch_resolution_unclamped" => say(
            "The game keeps fog at a low resolution to save time. This lifts that limit, for cleaner beams.",
        ),
        "alpha_transmission" => say("Sunlight glowing through leaves, curtains and shirts from behind."),
        "subsurface_scatter_quality" => say(
            "Light sinks a little into skin before it comes back out. This is what makes ears glow and faces look alive.",
        ),
        "timecycle_quality" => say("How finely the light and sky change as the day goes by."),
        "water_reflection_ssr" => say(
            "Uses what is already on screen as a mirror in the water. Quick, but it can't show what is out of view.",
        ),
        "water_tessellation_quality" => say("How finely waves are shaped. Higher gives rounder crests."),
        "ssro_sample_count" => say("More samples give smoother reflections and corners with less grain."),
        "manual_mip_bias" => say(
            "Picks sharper or softer textures than the game would. Go too sharp and surfaces shimmer as you move.",
        ),
        "small_cull_threshold" => say(
            "Things that take up less of the screen than this are left out. Lower shows more far-off clutter.",
        ),
        "imposter_quality" => say("Far trees and buildings are really flat pictures. This sets how good those pictures are."),
        "max_tex_upgrades_per_frame" => say(
            "Higher sharpens textures sooner after you arrive somewhere, and can cause small hitches.",
        ),
        "vehicle_lod_bias" => say("Makes the game use more or less detailed car models than it would by itself."),
        "hair_gpu_memory_budget" => say("Video memory kept for hair strands. More lets more people on screen have detailed hair."),
        "tessellation" => say("Splits surfaces into smaller pieces so ground and stone have real bumps."),
        "pom_quality" => say(
            "Makes flat textures such as brick and cobbles look as if they have depth, without real bumps.",
        ),
        "decal_quality" => say("Things laid on top of surfaces: bullet holes, dirt, road paint, graffiti."),
        "map_msaa" => say("Smooths the edges of lines and roads on the map."),
        "vrs_enabled" => with(
            "Spends less effort on parts of the picture you hardly notice, such as dark or blurred areas.",
            &[("Gives", "A little frame rate")],
        ),
        "async_compute_enabled" => say(
            "Lets the card work on two kinds of job at once. How much it helps depends on the card.",
        ),
        "transfer_queues_enabled" => say("Copies data to the card beside its drawing work, which can mean fewer hitches."),
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::super::catalog::{Tab, groups, words};
    use super::*;

    /// Each is short enough for its bubble, and none is for a setting that isn't there.
    #[test]
    fn tooltips_are_short_and_belong_to_a_row() {
        let mut count = 0;
        for tab in Tab::ALL {
            for &item in groups(*tab).iter().flat_map(|g| g.items) {
                let Some(tip) = tip(item) else { continue };
                count += 1;
                assert!((20..=260).contains(&tip.text.chars().count()), "{item:?}: {}", tip.text.chars().count());
                assert!(tip.text.ends_with('.') && !tip.text.contains("  "), "{item:?}");
                assert!(tip.facts.len() <= 3);
                for (label, value) in tip.facts {
                    assert!(label.chars().count() + value.chars().count() <= 48, "{item:?}: {label} {value}");
                }
            }
        }
        let source = include_str!("tips.rs");
        let body = &source[source.find("fn option").unwrap()..source.find("#[cfg(test)]").unwrap()];
        for line in body.lines().filter(|l| l.contains("=> ") && l.trim_start().starts_with('"')) {
            for key in line.split("=>").next().unwrap().split('|') {
                let key = key.trim().trim_matches('"');
                assert!(!words(key).label.is_empty(), "no setting {key}");
            }
        }
        assert!(count > 70, "{count}");
    }
}
