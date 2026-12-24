#!/bin/zsh
# Takes every picture of the site from the game itself, without a window.
#   cargo build --release -p client && site/tools/pictures.sh [NAME..]
# With names it takes only the shots that begin with one of them. CLIENT=path
# uses another build. Needs cwebp.
set -eu
root=${0:A:h:h:h}
client=${CLIENT:-$root/target/release/client}
out=$root/site/public/img
work=$(mktemp -d)
trap 'rm -rf $work' EXIT
wanted=("$@")
cd $root

town=(--scenario content/scenarios/term_2000.toml --hold 1)
live=(--scenario content/scenarios/term_2000.toml --live --lang th --panel --hold 700)
new=(--scenario content/scenarios/new_city.toml --live --lang th)

# shot WIDTHxHEIGHT "NAME.." ARGS..  A name for each picture that the call writes, in order.
shot() {
  local size=$1 names=(${=2}); shift 2
  if (( $#wanted )); then
    local hit=0 w
    for w in $wanted; do [[ $names[1] == $w* ]] && hit=1; done
    (( hit )) || return 0
  fi
  local dir=$work/$names[1]
  "$client" "$@" --size $size --capture $dir > $dir.log 2>&1 || { cat $dir.log; return 1 }
  local files=($dir/*.png(n)) i
  (( $#files == $#names )) || { echo "$names[1]: $#files pictures for $#names names"; return 1 }
  for i in {1..$#names}; do
    cwebp -quiet -q 80 -m 6 $files[i] -o $out/$names[i].webp
    cwebp -quiet -q 76 -m 6 -resize 960 0 $files[i] -o $out/$names[i]-s.webp
  done
  echo $names
}

# Three at a time: the graphics card is the limit.
{
  shot 2560x1280 "hour-0 hour-1 hour-2 hour-3 hour-4" $town --focus 580 596 --zoom 165 --tilt -23 --turn 180 --sky 6.2:fog,9:clear,17.8:clear,20:clear,23:rain
  shot 1920x1080 "road" $live --hold 3 --focus 108 121 --zoom 170 --draw avenue/curve 95,108:106,112:111,122
  shot 1920x1080 "zone" $live --hold 4 --focus 105 116 --zoom 130 --order avenue/curve 95,108:106,112:112,124 --order low 97,110:103,117 --order shops 104,110:110,115 --draw industry 106,117:114,124
  shot 1920x1080 "land-value" $live --hold 3 --focus 80 98 --zoom 420 --layer land_value
} & a=$!
{
  # Held ticks 30, 9000 and 24000: January 2000, June 2002 and July 2006.
  shot 1920x1080 "grow-0" $new --spectate --hold 30
  shot 1920x1080 "grow-1" $new --spectate --hold 9000
  shot 1920x1080 "grow-2" $new --spectate --hold 24000
} & b=$!
{
  shot 1920x1080 "treasury" $live --focus 80 98 --zoom 200 --page treasury
  shot 1920x1080 "rivals" $live --focus 80 98 --zoom 200 --page rivals
  shot 1920x1080 "countries" $new --panel --hold 3 --focus 330 330 --zoom 5200 --layer countries
  shot 1920x1080 "forest" $new --panel --hold 3 --focus 330 330 --zoom 5200 --layer forest
  shot 1920x1080 "found" $new --panel --hold 3
  shot 1600x900 "new-game" --menu --lang th --game islands:plenty:you-fishing,ai,off,ai-mines:42
  shot 1920x1080 "china night" $town --focus 80 98 --zoom 170 --tilt -20 --turn 300 --sky 17.7:clear,20.4:clear
  shot 1920x1080 "japan snow" $town --focus 580 100 --zoom 230 --tilt -22 --turn 330 --sky 12:clear,8:snow
  shot 1920x1080 "korea" $town --focus 78 602 --zoom 160 --tilt -15 --sky 10:clear
  shot 1920x1080 "singapore" $town --focus 580 600 --zoom 160 --tilt -15 --sky 9:clear
  shot 1920x1080 "suburb" $town --focus 100 100 --zoom 130 --tilt -18 --turn 60 --sky 17.4:clear
} & c=$!
failed=0
for lane in $a $b $c; do wait $lane || failed=1; done
exit $failed
