#!/usr/bin/env bash
# stills.sh VIEWER OUTDIR [frame]   the pictures of the menus: at every gate a commander awaits its besiegers -> OUTDIR/<place>.mips.webp (they belong into assets/ui/places)
set -euo pipefail
viewer=$1 out=$2 frame=${3:-0042} n=0; mkdir -p "$out"
while read -r place hero foes boss; do
  "$viewer" "$out/$place" "stand:$hero:$foes:$boss" 55 6 1920x1200 -3.9,-0.5,15.6 $n > "$out/$place.log" 2>&1
  magick "$out/$place/$frame.png" -quality 82 -define webp:method=6 "$out/$place.mips.webp"; n=$((n + 1))
done <<'GATES'
dawn_pass stone_warden gnawling,gnawling,rift_sapper cinder_colossus
tidal_causeway tide_walker shell_guard,void_caster,rift_sapper abyssal_leviathan
ember_foundry ember_ranger core_rusher,siege_lobber,gnawling cinder_colossus
frozen_bridge frost_oracle burrow_stalker,iron_colossus,gnawling dread_veil
green_cloister grove_artificer split_spore,field_mender,shell_guard green_regent
rift_citadel solar_vanguard chanting_acolyte,null_eye,shell_guard sun_crown_magus
GATES
