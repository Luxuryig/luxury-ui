const LIST: &str = "\
😀 grin smile happy
😂 laugh tears joy lol funny
🤣 rolling laugh floor rofl
😊 blush smile warm happy
😍 love heart eyes
🥰 love hearts smile
😘 kiss
😎 cool sunglasses
😉 wink
🙂 slight smile
🙃 upside down
😅 sweat laugh nervous
😇 angel halo
🤔 thinking hmm
🤨 eyebrow doubt
😐 neutral blank
😴 sleep zzz tired
🥱 yawn bored tired
😢 cry sad tear
😭 sob cry loud
🥺 pleading please puppy
😡 angry mad rage
🤯 mind blown exploding
😱 scream shock fear
😳 flushed embarrassed
🤗 hug
🤫 quiet shush secret
🙄 eye roll
😏 smirk
😬 grimace awkward
🤢 sick nauseated
🤒 ill fever thermometer
🥳 party celebrate birthday
🤩 star eyes wow
🥶 cold freezing
🥵 hot heat
💀 skull dead
👻 ghost halloween
🤖 robot
👽 alien
🤡 clown
💩 poop
❤️ heart red love
🧡 heart orange
💛 heart yellow
💚 heart green
💙 heart blue
💜 heart purple
🖤 heart black
🤍 heart white
💔 broken heart
💖 sparkling heart
💕 two hearts
💯 hundred perfect
💥 boom explosion
💫 dizzy star
💤 sleep zzz
👍 thumbs up yes good like
👎 thumbs down no bad dislike
👏 clap applause
🙌 raised hands praise
🙏 thanks please pray
👋 wave hello bye
🤝 handshake deal
✌️ peace victory
🤞 fingers crossed luck
👌 ok perfect
🤌 pinched fingers
💪 strong muscle flex
👀 eyes look see
👉 point right
👈 point left
👆 point up
👇 point down
🤷 shrug
🤦 facepalm
🔥 fire hot lit
✨ sparkles shine new
⭐ star
🌟 glowing star
⚡ lightning fast power
🌈 rainbow
☀️ sun sunny
🌙 moon night
☁️ cloud
🌧️ rain
❄️ snow snowflake winter
🌊 wave ocean sea water
🌸 blossom flower pink cherry
🌹 rose flower
🌻 sunflower
🌿 leaf herb plant
🌲 tree pine
🍀 clover luck
🐶 dog puppy
🐱 cat kitten
🦊 fox
🐻 bear
🐼 panda
🐸 frog
🦋 butterfly
🐝 bee
🦄 unicorn
🐧 penguin
🍕 pizza
🍔 burger
🍟 fries
🌮 taco
🍣 sushi
🍜 noodles ramen soup
🍩 donut
🍪 cookie
🎂 cake birthday
🍓 strawberry
🍉 watermelon
🍎 apple
☕ coffee tea
🍺 beer
🍷 wine
🥂 cheers toast glasses
🎉 party tada celebrate
🎁 gift present
🎈 balloon
🎄 christmas tree
🎃 pumpkin halloween
🏆 trophy win
🥇 gold medal first
⚽ football soccer ball
🏀 basketball
🎮 game controller
🎧 headphones music
🎵 music note
🎸 guitar
🎨 art paint palette
🎬 film movie clapper
📷 camera photo
💻 laptop computer
🖥️ desktop computer monitor
⌨️ keyboard
🖱️ mouse computer
📱 phone mobile
💾 save disk floppy
🔋 battery
💡 idea light bulb
🔍 search find
🔒 lock private
🔑 key
🔗 link
📎 clip attach
📌 pin
📅 calendar date
📈 chart up growth
📉 chart down
📦 package box
📝 note memo write
📚 books study
✏️ pencil edit
🗑️ trash bin delete
⚙️ settings gear
🛠️ tools build fix
🐛 bug
🚀 rocket launch ship
✈️ plane flight travel
🚗 car
🏠 home house
🌍 earth world globe
⏰ alarm clock time
⏳ hourglass wait
💰 money bag
💎 diamond gem luxury
👑 crown king queen
✅ check done yes
❌ cross no wrong
⚠️ warning
🚫 forbidden stop
❓ question
❗ exclamation
🔴 red circle
🟢 green circle
🟡 yellow circle
🔵 blue circle
→ arrow right
← arrow left
↑ arrow up
↓ arrow down
↔ arrow both
⇒ arrow double implies
↵ enter return
⌘ command mac
✓ check tick
✗ cross
• bullet dot
· middle dot
— long dash em
– short dash en
… ellipsis dots
« quote left
» quote right
“ quote open
” quote close
° degree temperature
± plus minus
× times multiply
÷ divide
≈ about approximately
≠ not equal
≤ less equal
≥ greater equal
∞ infinity
√ root
π pi
µ micro
Ω omega ohm
Δ delta change
½ half
¼ quarter
¾ three quarters
² squared two
³ cubed three
€ euro money
£ pound money
¥ yen yuan money
₪ shekel money
₹ rupee money
¢ cent money
© copyright
® registered
™ trademark
§ section paragraph
¿ question spanish
¡ exclamation spanish";

pub fn find(q: &str) -> Option<Vec<(&'static str, &'static str)>> {
    let asked = q.strip_prefix(':').or_else(|| q.strip_prefix("emoji").filter(|r| r.is_empty() || r.starts_with(' ')))?;
    let words: Vec<&str> = asked.split([' ', ':']).filter(|w| !w.is_empty()).collect();
    let all = LIST.lines().filter_map(|l| l.split_once(' '));
    let mut hits: Vec<(usize, (&str, &str))> = all.filter_map(|(face, names)| Some((words.iter().map(|w| place(names, w)).sum::<Option<usize>>()?, (face, names)))).collect();
    let whole = words.join(" ");
    hits.sort_by_key(|h| (h.0, h.1.1 != whole));
    Some(hits.into_iter().map(|h| h.1).collect())
}

fn place(names: &str, word: &str) -> Option<usize> {
    names.split(' ').enumerate().filter(|(_, n)| n.starts_with(word)).map(|(i, n)| i * 2 + (n != word) as usize).min()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn finds_faces_and_signs() {
        assert_eq!(find(":fire").unwrap()[0].0, "🔥");
        assert_eq!(find(":arrow right").unwrap()[0].0, "→");
        assert_eq!(find(":star").unwrap()[0].0, "⭐");
        assert_eq!(find("emoji heart").unwrap()[0].0, "❤️");
        assert_eq!(find(":").unwrap().len(), LIST.lines().count());
        assert!(find("emojis").is_none() && find("fire").is_none() && find(":qqq").unwrap().is_empty());
    }
}
