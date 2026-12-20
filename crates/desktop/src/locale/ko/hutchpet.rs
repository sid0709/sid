//! Korean for the HutchPet, Sid's floating sloth, and its card in Settings > Appearance.

pub(super) fn word(english: &str) -> Option<&'static str> {
    Some(match english {
        "HutchPet" => "HutchPet",
        "A small sloth floats over every app and acts out what the agent is doing, so you see when Sid works, waits for you or is done. Press it to open the agent, drag it to move it, right-click it to make it dance." => {
            "작은 나무늘보가 모든 앱 위에 떠서 에이전트가 하는 일을 몸짓으로 보여 줍니다. Sid가 일하는지, 나를 기다리는지, 끝냈는지 한눈에 알 수 있습니다. 누르면 에이전트가 열리고, 끌면 옮겨지고, 오른쪽 버튼으로 누르면 춤을 춥니다."
        }
        "Character" => "캐릭터",
        "Male" => "남성",
        "Female" => "여성",
        _ => return None,
    })
}
