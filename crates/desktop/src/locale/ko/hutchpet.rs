//! Korean for the HutchPet, Sid's floating sloth: its card in Settings > Appearance and its menu.

pub(super) fn word(english: &str) -> Option<&'static str> {
    Some(match english {
        "HutchPet" => "HutchPet",
        "Your mini pet: a small sloth floats over every app and acts out what the agent is doing, so you see when Sid works, waits for you or is done. Press it to open the agent, drag it to move it, right-click it for its menu, where you can also hide it." => {
            "미니 펫: 작은 나무늘보가 모든 앱 위에 떠서 에이전트가 하는 일을 몸짓으로 보여 줍니다. Sid가 일하는지, 나를 기다리는지, 끝냈는지 한눈에 알 수 있습니다. 누르면 에이전트가 열리고, 끌면 옮겨지고, 오른쪽 버튼으로 누르면 메뉴가 열립니다. 메뉴에서 숨길 수도 있습니다."
        }
        "Character" => "캐릭터",
        "Male" => "남성",
        "Female" => "여성",
        "Size" => "크기",
        // Its menu, a right click on the sloth.
        "Open Agent" => "에이전트 열기",
        "Dance" => "춤추기",
        "Move Back to the Corner" => "구석으로 되돌리기",
        "HutchPet Settings…" => "HutchPet 설정…",
        "Hide HutchPet" => "HutchPet 숨기기",
        _ => return None,
    })
}
