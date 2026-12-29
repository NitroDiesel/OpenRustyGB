//! Exercise actual driver selectors with synthetic December registrations.
use openrustygb_domain::hardware::registrations;
use openrustygb_driver_api::HidEndpointInfo;
use std::sync::Arc;

#[path = "../src/recognition.rs"]
mod recognition;

fn hex(s: &str) -> u16 {
    u16::from_str_radix(s, 16).unwrap()
}

#[test]
fn usb_serial_identities() {
    use openrustygb_driver_hyte_mousemat as cnvs;
    use openrustygb_driver_hyte_nexus as nexus;
    use openrustygb_driver_nollie::serial;
    let mut count = 0;
    for row in registrations().iter().filter(|r| r.transport == "Serial") {
        let (v, p) = row.ids.split_once(':').unwrap();
        let ids = (hex(v), hex(p));
        macro_rules! fixed {
            ($d:ident) => {
                ids == ($d::USB_VENDOR_ID, $d::USB_PRODUCT_ID)
            };
        }
        let found = match row.driver {
            "nollie" => serial::identify(ids.0, ids.1).is_some(),
            "hyte-mousemat" => ids.0 == cnvs::VENDOR_ID && cnvs::PRODUCT_IDS.contains(&ids.1),
            "hyte-nexus" => {
                ids.0 == nexus::USB_VENDOR_ID
                    && matches!(ids.1, nexus::Q60_PRODUCT_ID | nexus::NP50_PRODUCT_ID)
            }
            "blinkytape" => fixed!(openrustygb_driver_blinkytape),
            "nzxt-hue-plus" => fixed!(openrustygb_driver_nzxt_hue_plus),
            "skydimo-serial" => fixed!(openrustygb_driver_skydimo_serial),
            _ => false,
        };
        assert!(found, "{}", row.name);
        count += 1;
    }
    assert_eq!(count, 13);
}

#[test]
#[allow(
    clippy::too_many_lines,
    reason = "One explicit mapping per driver to cover every HID registration"
)]
fn peripheral_selectors_agree_with_the_catalog() {
    let mut missing = Vec::new();
    let mut total = 0;
    let mut dedicated_lighting = 0;
    for row in registrations()
        .iter()
        .filter(|r| r.transport == "HID" && !r.ids.contains('*'))
    {
        let (vendor, product) = row.ids.split_once(':').unwrap();
        let mut ep = HidEndpointInfo::new(
            Arc::from(&b"synthetic"[..]),
            hex(vendor),
            hex(product),
            0,
            0,
            0,
            None,
            None,
            None,
        );
        for field in row.selectors.split_whitespace() {
            match field.split_once('=') {
                Some(("I", value)) => ep.interface_number = i32::from(hex(value)),
                Some(("P", value)) => ep.usage_page = hex(value),
                Some(("U", value)) => ep.usage = hex(value),
                _ => {}
            }
        }
        if !row.applies_here() {
            continue;
        }
        let found = match row.driver {
            "razer" => openrustygb_driver_razer::match_detector(&ep).is_some(),
            "steelseries" => openrustygb_driver_steelseries::match_detector(&ep).is_some(),
            "asus-aura-usb" => openrustygb_driver_asus_aura_usb::match_detector(&ep).is_some(),
            "corsair-peripheral" => {
                openrustygb_driver_corsair_peripheral::match_model(&ep).is_some()
            }
            "corsair-peripheral-v2" => {
                openrustygb_driver_corsair_peripheral_v2::match_model(&ep).is_some()
            }
            "hyperx-keyboard" => openrustygb_driver_hyperx_keyboard::match_model(&ep).is_some(),
            "hyperx-mouse" => openrustygb_driver_hyperx_mouse::match_model(&ep).is_some(),
            "hyperx-pulsefire-haste2" => openrustygb_driver_hyperx_pulsefire_haste2::matches(&ep),
            "wooting-keyboard" => {
                if ep.usage_page == 0 {
                    ep.usage_page = openrustygb_driver_wooting_keyboard::CONFIG_USAGE_PAGE_V3;
                }
                openrustygb_driver_wooting_keyboard::claim(&ep).is_some()
            }
            "a4tech-bloody" => openrustygb_driver_a4tech_bloody::match_model(&ep).is_some(),
            "acer-nitro-hid" => openrustygb_driver_acer_nitro_hid::matches(&ep),
            "alienware" => openrustygb_driver_alienware::matches(&ep),
            "alienware-keyboard" => openrustygb_driver_alienware_keyboard::matches(&ep),
            "alienware-monitor" => openrustygb_driver_alienware_monitor::match_model(&ep).is_some(),
            "amd-wraith-prism" => openrustygb_driver_amd_wraith_prism::matches(&ep),
            "anne-pro-2" => openrustygb_driver_anne_pro_2::match_model(&ep).is_some(),
            "aoc-amm700-mousemat" => openrustygb_driver_aoc_amm700_mousemat::matches(&ep),
            "aoc-gm500-mouse" => openrustygb_driver_aoc_gm500_mouse::matches(&ep),
            "aoc-keyboard" => openrustygb_driver_aoc_keyboard::match_model(&ep).is_some(),
            "areson-mice" => openrustygb_driver_areson_mice::match_model(&ep).is_some(),
            "asrock-polychrome-usb" => {
                openrustygb_driver_asrock_polychrome_usb::match_model(&ep).is_some()
            }
            "asus-aura-core" => openrustygb_driver_asus_aura_core::matches(&ep),
            "asus-legacy-usb" => openrustygb_driver_asus_legacy_usb::match_device(&ep).is_some(),
            "asus-monitor" => openrustygb_driver_asus_monitor::match_model(&ep).is_some(),
            "cherry-keyboard" => openrustygb_driver_cherry_keyboard::match_model(&ep).is_some(),
            "clevo-keyboard" => openrustygb_driver_clevo_keyboard::matches(&ep),
            "clevo-lightbar" => openrustygb_driver_clevo_lightbar::matches(&ep),
            "cooler-master" => openrustygb_driver_cooler_master::matches(&ep),
            "corsair-commander-core" => openrustygb_driver_corsair_commander_core::matches(&ep),
            "corsair-hydro-platinum" => {
                openrustygb_driver_corsair_hydro_platinum::match_model(&ep).is_some()
            }
            "corsair-icue-link" => openrustygb_driver_corsair_icue_link::matches(&ep),
            "corsair-lighting-node" => openrustygb_driver_corsair_lighting_node::matches(&ep),
            "corsair-void" => openrustygb_driver_corsair_void::matcher(&ep).is_some(),
            "cougar" => openrustygb_driver_cougar::match_device(&ep).is_some(),
            "creative-xg6" => openrustygb_driver_creative_xg6::matches(&ep),
            "cryorig-h7-quad-lumi" => openrustygb_driver_cryorig_h7_quad_lumi::matches(&ep),
            "dark-project-kd3b-v2" => openrustygb_driver_dark_project_kd3b_v2::matches(&ep),
            "das-keyboard" => openrustygb_driver_das_keyboard::match_model(&ep).is_some(),
            "dream-cheeky-webmail-notifier" => {
                openrustygb_driver_dream_cheeky_webmail_notifier::matches(&ep)
            }
            "drgb" => openrustygb_driver_drgb::match_model(&ep).is_some(),
            "ducky-keyboard" => openrustygb_driver_ducky_keyboard::match_model(&ep).is_some(),
            "edifier-halo" => openrustygb_driver_edifier_halo::matches(&ep),
            "ek-loop-connect" => openrustygb_driver_ek_loop_connect::matches(&ep),
            "elgato-stream-deck-mk2" => openrustygb_driver_elgato_stream_deck_mk2::matches(&ep),
            "evga-usb" => openrustygb_driver_evga_usb::matches(&ep),
            "evision-keyboard" => openrustygb_driver_evision_keyboard::matches(&ep),
            "fnatic-streak" => openrustygb_driver_fnatic_streak::match_model(&ep).is_some(),
            "fractal-design" => openrustygb_driver_fractal_design::matcher(&ep).is_some(),
            "gaizonggai-keyboard" => openrustygb_driver_gaizonggai_keyboard::matches(&ep).is_some(),
            "gamesir-nova-lite-2" => openrustygb_driver_gamesir_nova_lite_2::matches(&ep),
            "gigabyte-aorus-atc800" => openrustygb_driver_gigabyte_aorus_atc800::matches(&ep),
            "gigabyte-aorus-c300-glass" => {
                openrustygb_driver_gigabyte_aorus_c300_glass::matches(&ep)
            }
            "gigabyte-aorus-laptop" => {
                openrustygb_driver_gigabyte_aorus_laptop::match_model(&ep).is_some()
            }
            "gigabyte-aorus-m2" => openrustygb_driver_gigabyte_aorus_m2::matches(&ep),
            "gigabyte-castor3" => openrustygb_driver_gigabyte_castor3::matches(&ep),
            "gigabyte-rgb-fusion2-usb" => openrustygb_driver_gigabyte_rgb_fusion2_usb::matches(&ep),
            "glorious-model-i" => openrustygb_driver_glorious_model_i::matches(&ep),
            "holtek" => openrustygb_driver_holtek::matches(&ep),
            "hp-omen-30l" => openrustygb_driver_hp_omen_30l::matches(&ep),
            "hyperx-microphone" => openrustygb_driver_hyperx_microphone::match_model(&ep).is_some(),
            "hyperx-microphone-v2" => openrustygb_driver_hyperx_microphone_v2::matches(&ep),
            "hyperx-mousemat" => openrustygb_driver_hyperx_mousemat::match_model(&ep).is_some(),
            "hyte-keeb-tkl" => openrustygb_driver_hyte_keeb_tkl::matches(&ep),
            "instant-mice" => openrustygb_driver_instant_mice::match_model(&ep).is_some(),
            "intel-arc-a770-le" => openrustygb_driver_intel_arc_a770_le::matches(&ep),
            "ionico" => openrustygb_driver_ionico::match_model(&ep).is_some(),
            "jginyue-internal-usb" => openrustygb_driver_jginyue_internal_usb::matches(&ep),
            "jginyue-internal-usb-v2" => {
                openrustygb_driver_jginyue_internal_usb_v2::matches(&ep, "JGINYUE")
            }
            "keychron-keyboard" => openrustygb_driver_keychron_keyboard::matches(&ep),
            "klipsch-lumina" if row.selectors == "-" => {
                openrustygb_driver_klipsch_lumina::excludes_generic_lamp_array(
                    ep.vendor_id,
                    ep.product_id,
                )
            }
            "klipsch-lumina" => openrustygb_driver_klipsch_lumina::matches(&ep),
            "lego-dimensions-toypad" => openrustygb_driver_lego_dimensions_toypad::matches(&ep),
            "lenovo-motherboard" => openrustygb_driver_lenovo_motherboard::matches(&ep),
            "lenovo-usb" => openrustygb_driver_lenovo_usb::matches(&ep),
            "lexip-np93-alpha" => openrustygb_driver_lexip_np93_alpha::matches(&ep),
            "lg-monitor" => openrustygb_driver_lg_monitor::matches(&ep),
            "lian-li" => openrustygb_driver_lian_li::match_hid(&ep).is_some(),
            "light-salt" => openrustygb_driver_light_salt::matches(&ep),
            "logitech" => openrustygb_driver_logitech::match_detector(&ep).is_some(),
            "luxafor-flag" => openrustygb_driver_luxafor_flag::matches(&ep),
            "madcatz-cyborg-light" => openrustygb_driver_madcatz_cyborg_light::matches(&ep),
            "marsback-m1" => openrustygb_driver_marsback_m1::matches(&ep),
            "mintaka-keyboard" => openrustygb_driver_mintaka_keyboard::matches(&ep),
            "mnt-keyboard" => openrustygb_driver_mnt_keyboard::match_model(&ep).is_some(),
            "mountain-keyboard" => openrustygb_driver_mountain_keyboard::matches(&ep),
            "msi-3-zone-keyboard" => openrustygb_driver_msi_3_zone_keyboard::matches(&ep),
            "msi-clutch" => openrustygb_driver_msi_clutch::matches(&ep),
            "msi-keyboard" => openrustygb_driver_msi_keyboard::match_model(&ep).is_some(),
            "msi-laptop" if matches!(ep.product_id, 0x113A | 0x114B) => {
                use openrustygb_driver_msi_laptop as m;
                m::identify_ge68(
                    &ep,
                    &m::SystemIdentity {
                        manufacturer: m::SUPPORTED_MANUFACTURER.into(),
                        product_name: m::GE68_PRODUCT.into(),
                    },
                )
                .is_some()
            }
            "msi-laptop" => {
                use openrustygb_driver_msi_laptop as m;
                m::match_device(
                    &ep,
                    &m::SystemIdentity {
                        manufacturer: m::SUPPORTED_MANUFACTURER.into(),
                        product_name: m::SUPPORTED_PRODUCT.into(),
                    },
                )
                .is_some()
            }
            "msi-monitor" => openrustygb_driver_msi_monitor::matches(&ep),
            "msi-motherboard" => openrustygb_driver_msi_motherboard::matches(&ep),
            "msi-optix" => openrustygb_driver_msi_optix::matches(&ep),
            "msi-vigor-gk30" => openrustygb_driver_msi_vigor_gk30::matches(&ep),
            "n5312a-mouse" => openrustygb_driver_n5312a_mouse::matches(&ep),
            "nollie" => openrustygb_driver_nollie::match_model(&ep).is_some(),
            "nvidia-esa-xps-730x" => openrustygb_driver_nvidia_esa_xps_730x::matches(&ep),
            "nzxt-hue1" => openrustygb_driver_nzxt_hue1::matches(&ep),
            "nzxt-hue2" => openrustygb_driver_nzxt_hue2::matches(&ep),
            "nzxt-kraken" => openrustygb_driver_nzxt_kraken::match_model(&ep).is_some(),
            "nzxt-lift-mouse" => openrustygb_driver_nzxt_lift_mouse::matches(&ep),
            "oks-keyboard" => openrustygb_driver_oks_keyboard::matches(&ep),
            "patriot-viper-v550" => openrustygb_driver_patriot_viper_v550::matches(&ep),
            "qmk" => openrustygb_driver_qmk::match_detector(&ep).is_some(),
            "realtek-argb" => openrustygb_driver_realtek_argb::matches(&ep),
            "realtek-bridge" => openrustygb_driver_realtek_bridge::match_model(&ep).is_some(),
            "red-square-keyrox" => openrustygb_driver_red_square_keyrox::match_model(&ep).is_some(),
            "redragon-mice" => openrustygb_driver_redragon_mice::match_model(&ep).is_some(),
            "robobloq-light-strip" => openrustygb_driver_robobloq_light_strip::matches(&ep),
            "roccat" => openrustygb_driver_roccat::match_detector(&ep).is_some(),
            "royuan-keyboard" => openrustygb_driver_royuan_keyboard::matches(&ep),
            "sayodevice-e1" => openrustygb_driver_sayodevice_e1::matches(&ep),
            "sinowealth" => openrustygb_driver_sinowealth::matches(&ep),
            "skydimo-sk0902" => openrustygb_driver_skydimo_sk0902::matches(&ep),
            "skyloong-gk104-pro" => openrustygb_driver_skyloong_gk104_pro::matches(&ep),
            "sony-gamepad" => openrustygb_driver_sony_gamepad::match_model(&ep).is_some(),
            "srgbmods" => openrustygb_driver_srgbmods::detector_name(&ep).is_some(),
            "tecknet-m008" => openrustygb_driver_tecknet_m008::matches(&ep),
            "thermaltake-poseidon-z-rgb" => {
                openrustygb_driver_thermaltake_poseidon_z_rgb::matches(&ep)
            }
            "thermaltake-riing" => openrustygb_driver_thermaltake_riing::match_model(&ep).is_some(),
            "thingm-blink1-mk2" => openrustygb_driver_thingm_blink1_mk2::matches(&ep),
            "trust-gxt" => openrustygb_driver_trust_gxt::match_model(&ep).is_some(),
            "turtle-beach-kp7" => openrustygb_driver_turtle_beach_kp7::matches(&ep),
            "valkyrie-vk99" => openrustygb_driver_valkyrie_vk99::match_model(&ep).is_some(),
            "viewsonic-monitor" => openrustygb_driver_viewsonic_monitor::match_model(&ep).is_some(),
            "winbond-gaming-keyboard" => openrustygb_driver_winbond_gaming_keyboard::matches(&ep),
            "witmod-keyboard" => openrustygb_driver_witmod_keyboard::matches(&ep),
            "wushi-l50" => openrustygb_driver_wushi_l50::matches(&ep),
            "xpg-summoner" => openrustygb_driver_xpg_summoner::matches(&ep),
            "zalman-z-sync" => openrustygb_driver_zalman_z_sync::matches(&ep),
            "zet-keyboard" => openrustygb_driver_zet_keyboard::matches(&ep),
            _ => panic!("no matcher for {}", row.driver),
        };
        total += 1;
        let identity = recognition::identify(&ep);
        if row.dedicated_lighting() {
            dedicated_lighting += 1;
            let (rule, label) = recognition::selector(ep.vendor_id, ep.product_id).unwrap();
            assert!(rule.matches(&ep));
            assert_eq!(label, row.name);
        }
        if let Some((family, name)) = identity {
            assert_eq!((family, name), (row.driver, row.name));
            assert!(row.dedicated_lighting());
            assert!(!found, "{} also selects a standard family path", row.name);
        } else if !found {
            missing.push(format!(
                "{} {} {} {}",
                row.driver, row.name, row.ids, row.selectors
            ));
        }
    }
    assert_eq!(missing, Vec::<String>::new(), "{total} checked");
    assert_eq!(dedicated_lighting, 18);
    assert_eq!(
        total,
        registrations()
            .iter()
            .filter(|row| row.transport == "HID" && !row.ids.contains('*') && row.applies_here())
            .count()
    );
}

#[test]
fn pci_driver_coverage() {
    let mut missing = Vec::new();
    let mut count = 0;
    for row in registrations().iter().filter(|r| r.transport == "PCI") {
        let mut ids = row.ids.split([' ', ':']).map(hex);
        let [vendor, device, subsystem_vendor, subsystem_device] =
            std::array::from_fn(|_| ids.next().unwrap());
        macro_rules! lookup {
            ($func:path) => {
                $func(vendor, device, subsystem_vendor, subsystem_device)
            };
        }
        macro_rules! by_ids {
            ($driver:ident) => {
                $driver::match_detector($driver::PciIds {
                    vendor,
                    device,
                    subsystem_vendor,
                    subsystem_device,
                })
                .is_some()
            };
        }
        let found = match row.driver {
            "asrock-smbus" => lookup!(openrustygb_driver_asrock_smbus::match_gpu),
            "asus-aura-gpu" => by_ids!(openrustygb_driver_asus_aura_gpu),
            "colorful-gpu" => by_ids!(openrustygb_driver_colorful_gpu),
            "colorful-turing-gpu" => by_ids!(openrustygb_driver_colorful_turing_gpu),
            "ene-smbus" => lookup!(openrustygb_driver_ene_smbus::match_gpu).is_some(),
            "evga-ampere-gpu" => lookup!(openrustygb_driver_evga_ampere_gpu::match_pci).is_some(),
            "evga-gp102-gpu" => by_ids!(openrustygb_driver_evga_gp102_gpu),
            "evga-pascal-gpu" => by_ids!(openrustygb_driver_evga_pascal_gpu),
            "evga-turing-gpu" => {
                lookup!(openrustygb_driver_evga_turing_gpu::match_detector).is_some()
            }
            "galax-gpu" => lookup!(openrustygb_driver_galax_gpu::match_pci).is_some(),
            "gigabyte-rgb-fusion-gpu" => by_ids!(openrustygb_driver_gigabyte_rgb_fusion_gpu),
            "gigabyte-rgb-fusion2-blackwell-gpu" => {
                lookup!(openrustygb_driver_gigabyte_rgb_fusion2_blackwell_gpu::match_pci).is_some()
            }
            "gigabyte-rgb-fusion2-gpu" => {
                !lookup!(openrustygb_driver_gigabyte_rgb_fusion2_gpu::match_detectors).is_empty()
            }
            "manli-gpu" => by_ids!(openrustygb_driver_manli_gpu),
            "msi-gpu" => lookup!(openrustygb_driver_msi_gpu::match_pci).is_some(),
            "nvidia-illumination" => openrustygb_driver_nvidia_illumination::matching_detectors(
                openrustygb_driver_nvidia_illumination::PciIds {
                    vendor,
                    device,
                    subsystem_vendor,
                    subsystem_device,
                },
            )
            .iter()
            .any(|d| d.name == row.name && d.treats_rgbw_as_rgb == (row.selectors == "NVAPI=RGB")),
            "palit-gpu" => by_ids!(openrustygb_driver_palit_gpu),
            "pny-argb-epic-x-gpu" => by_ids!(openrustygb_driver_pny_argb_epic_x_gpu),
            "pny-lovelace-gpu" => by_ids!(openrustygb_driver_pny_lovelace_gpu),
            "powercolor-gpu" => lookup!(openrustygb_driver_powercolor_gpu::match_pci).is_some(),
            "sapphire-gpu" => lookup!(openrustygb_driver_sapphire_gpu::match_pci).is_some(),
            "zotac-blackwell-gpu" => {
                lookup!(openrustygb_driver_zotac_blackwell_gpu::match_detector).is_some()
            }
            "zotac-turing-gpu" => by_ids!(openrustygb_driver_zotac_turing_gpu),
            "zotac-v2-gpu" => lookup!(openrustygb_driver_zotac_v2_gpu::match_pci).is_some(),
            _ => panic!("unhandled PCI driver {}", row.driver),
        };
        count += 1;
        if !found {
            missing.push(format!("{} {}", row.driver, row.ids));
        }
    }
    assert_eq!(count, 976);
    assert_eq!(missing, Vec::<String>::new());
}
