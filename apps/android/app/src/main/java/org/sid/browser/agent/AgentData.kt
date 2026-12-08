package org.sid.browser.agent

/*
 * Demo data for the agent screens. It mirrors the seed of the design prototype word for word, so a screen here and
 * the same screen there read the same. Nothing is loaded from the core: this is the fixed picture the UI is built on.
 * The copy is Korean only for now; it moves into strings_agent.xml (en and ko) when the screens get their logic.
 */
internal object AgData {
    val nodes = listOf(
        AgNode("mail", NodeKind.App, "메일", "mail", .13f, .15f, true, 1, "받은 편지함을 읽고 답장 초안을 써요.", listOf("모임 신청 마감 메일을 찾았어요", "영수증 메일 12통을 분류했어요")),
        AgNode("cal", NodeKind.App, "캘린더", "cal", .87f, .15f, true, 1, "일정을 읽고 알림을 만들어요.", listOf("오늘 일정 3개를 읽었어요", "마감 알림을 추가했어요")),
        AgNode("note", NodeKind.App, "메모", "note", .93f, .55f, true, 2, "결과를 메모로 저장해 둬요.", listOf("장보기 목록을 저장했어요")),
        AgNode("map", NodeKind.App, "지도", "pin", .28f, .78f, false, 0, "가까운 가게와 거리를 알려 줘요.", emptyList()),
        AgNode("drive", NodeKind.App, "드라이브", "cloud", .90f, .80f, false, 0, "파일을 찾아 읽어요.", emptyList()),
        AgNode("form", NodeKind.Skill, "신청서", "file", .31f, .31f, true, 1, "입력창을 알아보고 내 정보로 채워요. 제출은 항상 먼저 물어요.", listOf("한 접시 모임 신청서")),
        AgNode("sum", NodeKind.Skill, "요약", "reader", .69f, .31f, true, 0, "긴 글을 3줄로 줄이고 출처를 달아요.", listOf("새벽신문 기사 3줄 요약")),
        AgNode("pick", NodeKind.Skill, "비교", "scale", .72f, .70f, true, 0, "후보를 모아 조건에 맞게 비교하고, 고르는 건 나에게 맡겨요.", listOf("저녁 메뉴 후보 3개")),
        AgNode("web", NodeKind.Web, "웹", "globe", .12f, .57f, true, 1, "에이전트 전용 탭에서 사이트를 열어 읽고 눌러요. 내 탭은 건드리지 않아요.", listOf("club.example", "recipes.example")),
        AgNode("mem", NodeKind.Mem, "기억", "net", .5f, .79f, true, 1, "", emptyList()),
    )

    val mems = listOf(
        Mem("id", "이름 · 이메일", "홍길동 · sample@example.com", "모임 신청에서 알려 주셨어요", 2),
        Mem("spice", "매운 음식은 덜 좋아해요", "", "레시피를 고를 때 배웠어요", 5),
        Mem("quick", "평일 저녁은 20분 안쪽으로", "", "최근 저녁 메뉴에서 배웠어요", 3),
        Mem("area", "서울 마포구 근처에 살아요", "", "지도 앱 연결에서 가져왔어요", 1),
        Mem("brief", "읽을거리는 3줄 요약부터", "", "요약 요청에서 배웠어요", 4),
    )

    val today = listOf(
        TodayItem("brief", "08:30", "아침 브리핑", "Sid가 새벽신문 3줄 요약을 보냈어요", "반복", bySid = true, done = true),
        TodayItem("club", "16:00", "한 접시 모임 신청", "오늘 18:00 마감 · 메일에서 찾았어요", "메일", mission = "club"),
        TodayItem("dinner", "17:30", "저녁 메뉴 정하기", "평일마다 이 시간에 정해요", "기억", mission = "dinner"),
        TodayItem("read", "20:00", "새벽신문 “시크릿 모드” 글", "읽기 목록에 있어요 · 3줄로 정리", "읽기 목록", mission = "news"),
        TodayItem("tmr", "내일 08:30", "출근 전 새벽신문 브리핑", "매일 아침 Sid가 알아서 해요", "반복", bySid = true, auto = true, autoOn = true),
    )

    val sched = listOf(
        Sched("s1", "출근 전 새벽신문 브리핑", "매일 08:30", false, Dev.Cloud, true, "내일 08:30", "오늘 08:30 · 기사 3편을 3줄씩 정리했어요"),
        Sched("s2", "한 접시 모임 남은 자리 감시", "자리가 생기면", true, Dev.Cloud, true, "하루 한 번 확인", "오늘 09:00 · 남은 자리 3"),
    )

    val hist = listOf(
        Hist("h1", "새벽신문 아침 브리핑", "오늘 08:30", "기사 3편을 3줄씩 정리했어요", null),
        Hist("h2", "영수증 메일 분류", "어제 21:40", "12통을 “영수증” 라벨로 옮겼어요", "라벨을 원래대로 돌렸어요"),
    )

    // ---- the routes (stops) of each mission

    val clubPhases = listOf(Phase("열기", 0, 2), Phase("입력", 3, 5), Phase("확인", 6, 6, 'g'), Phase("제출", 7, 7, 'l'), Phase("접수", 8, 8))
    val newsPhases = listOf(Phase("열기", 0, 0), Phase("찾기", 1, 2), Phase("읽기", 3, 3), Phase("요약", 4, 4))
    val dinnerPhases = listOf(Phase("열기", 0, 0), Phase("후보", 1, 2), Phase("고르기", 3, 3, 'g'), Phase("장보기", 4, 6), Phase("정리", 7, 7))
    val recipePhases = listOf(Phase("찾기", 0, 0), Phase("체크", 1, 1), Phase("정리", 2, 2))

    val clubSteps = listOf("모임 페이지 열기", "신청하기 찾기", "신청서 열기", "이름 입력", "이메일 입력", "인원 고르기", "제출 전에 확인받기", "동의 표시하고 제출", "접수 확인")
    val newsSteps = listOf("새벽신문 열기", "기사 목록에서 시크릿 기사 찾기", "기사 열기", "본문 읽기", "3줄로 요약하기")
    val dinnerSteps = listOf("레시피 사이트 열기", "후보 레시피 훑어보기", "조건에 맞게 비교하기", "후보 중에서 고르기", "고른 레시피 열기", "재료 목록 찾기", "재료를 하나씩 체크하기", "장보기 목록 정리")
    val recipeSteps = listOf("재료 목록 찾기", "재료를 하나씩 체크하기", "장보기 목록 정리")

    const val CLUB_TITLE = "한 접시 모임 신청하기"
    const val NEWS_TITLE = "새벽신문에서 시크릿 모드 기사 찾아 3줄 요약"
    const val DINNER_TITLE = "오늘 저녁 정하고 장보기 목록 만들기"
    const val RECIPE_TITLE = "재료 체크해서 장보기 목록 만들기"

    // ---- plans

    fun clubPass(whenK: When = When.Now, where: Dev = Dev.Phone) = PassSpec(
        "club", CLUB_TITLE, "입력할 수 있어요 · 제출은 확인 후에만", clubPhases, "club.example", listOf("이름 · 이메일"), 1, true, "약 2분", whenK = whenK, where = where,
    )

    fun newsPass(whenK: When = When.Now, where: Dev = Dev.Phone) = PassSpec(
        "news", NEWS_TITLE, "읽기만 해요", newsPhases, "news.example", listOf("읽을거리는 3줄 요약…"), 0, false, "약 1분", whenK = whenK, where = where,
    )

    fun dinnerPass(params: String = "2명 · 15분 안쪽") = PassSpec(
        "dinner", DINNER_TITLE, "후보를 모아 비교해요 · 고르는 건 내가 해요", dinnerPhases, "recipes.example",
        listOf("매운 음식은 덜 좋아…", "평일 저녁은 20분…"), 1, false, "약 1분", params = params,
    )

    // ---- missions

    fun approve() = Mission(
        "fx-approve", CLUB_TITLE, MState.Needs, clubSteps, 6, clubPhases, listOf("club.example"), listOf("web", "form", "mem:id"), key = "club",
        confirm = Confirm(
            "이렇게 신청할까요?", "제출하면 되돌릴 수 없어요.", "club.example",
            listOf("이름" to "홍길동", "이메일" to "sample@example.com", "인원" to "2명"),
            listOf("개인정보 수집·이용 동의에 체크해요", "신청서를 제출해요"),
            "신청하기", listOf("내용 고치기" to false, "취소" to true),
        ),
    )

    fun choose(): Mission {
        val opts = listOf(
            Opt(
                "tomato-egg", "토마토 달걀볶음", 12, listOf("15분", "2인분", "쉬움"), "조건에 딱 맞아요", 0,
                listOf(Why(1, "15분이라 15분 안쪽이에요"), Why(1, "2인분이라 2명에 딱 맞아요"), Why(0, "평일 저녁은 20분 안쪽으로 → 15분이라 괜찮아요"), Why(2, "쉬움 · 재료 6가지")), true, "Sid 추천",
            ),
            Opt(
                "cucumber", "새콤한 오이무침", 130, listOf("10분", "2인분", "쉬움"), "조건에 딱 맞아요", 0,
                listOf(Why(1, "10분이라 15분 안쪽이에요"), Why(1, "2인분이라 2명에 딱 맞아요"), Why(0, "매운 음식은 덜 좋아해요 → 고춧가루를 줄여도 돼요"), Why(2, "반찬이에요 · 밥과 함께 먹으면 좋아요")), false, "",
            ),
            Opt(
                "soy-egg-rice", "간장 달걀밥", 42, listOf("8분", "1인분", "아주 쉬움"), "조건에 가까워요", 1,
                listOf(Why(1, "8분이라 15분 안쪽이에요"), Why(1, "1인분이라 2명이면 두 번 만들어야 해요", neg = true), Why(0, "평일 저녁은 20분 안쪽으로 → 가볍게 끝나는 메뉴예요"), Why(2, "아주 쉬움 · 재료 5가지")), false, "",
            ),
        )
        return Mission(
            "fx-choose", DINNER_TITLE, MState.Needs, dinnerSteps, 3, dinnerPhases, listOf("recipes.example"), listOf("web", "pick", "mem:spice", "mem:quick"), key = "dinner",
            options = opts, optBody = "2명 · 15분 안쪽 기준으로 후보 3개를 비교했어요. 고르는 건 직접 해 주세요.",
        )
    }

    fun blocked(kind: ErrKind): Mission = when (kind) {
        ErrKind.Login -> Mission(
            "fx-login", CLUB_TITLE, MState.Blocked, clubSteps, 1, clubPhases, listOf("club.example"), listOf("web", "form"), key = "club",
            err = ErrInfo(ErrKind.Login, "로그인이 필요해요", "club.example이 로그인을 요구해요. 비밀번호는 Sid가 입력하지 않아요. 내 탭에서 로그인한 뒤 이어서 하게 해 주세요.", "지금까지 한 일은 그대로 두었어요", "탭에서 로그인하기"),
        )
        ErrKind.Site, ErrKind.Net -> Mission(
            "fx-site", CLUB_TITLE, MState.Error, clubSteps, 2, clubPhases, listOf("club.example"), listOf("web", "form"), key = "club",
            err = ErrInfo(ErrKind.Site, "사이트가 바뀐 것 같아요", "“신청하기” 버튼을 찾지 못했어요. 사이트 구성이 달라졌을 수 있어요.", "아무것도 제출하지 않았고, 입력한 내용은 지웠어요", "다시 시도"),
        )
        ErrKind.Perm -> Mission(
            "fx-perm", "영수증 메일 분류", MState.Blocked,
            listOf("받은 편지함 열기", "영수증 메일 찾기", "라벨 만들기", "7/12통 옮기는 중", "남은 메일 옮기기", "요약 정리"), 3,
            listOf(Phase("열기", 0, 0), Phase("찾기", 1, 1), Phase("분류", 2, 4), Phase("정리", 5, 5)), listOf("mail"), listOf("mail", "sum"), key = "news",
            err = ErrInfo(ErrKind.Perm, "권한이 바뀌어 멈췄어요", "메일 연결을 끊어서 “영수증 메일 분류”를 계속할 수 없어요.", "12통 중 7통까지만 옮겼어요 · 지금 되돌릴 수도 있어요", "메일 다시 연결", node = "mail"),
        )
    }

    fun running() = listOf(
        Mission("fx-run1", CLUB_TITLE, MState.Running, clubSteps, 4, clubPhases, listOf("club.example"), listOf("web", "form", "mem:id"), device = Dev.Mac, key = "club"),
        Mission("fx-run2", NEWS_TITLE, MState.Paused, newsSteps, 2, newsPhases, listOf("news.example"), listOf("web", "sum"), note = "다음 단계로 갈까요?", stepWait = true, key = "news"),
        Mission("fx-run3", RECIPE_TITLE, MState.Queued, recipeSteps, 0, recipePhases, listOf("recipes.example"), listOf("web", "pick"), device = Dev.Cloud, queueNote = "recipes.example를 다른 미션이 쓰고 있어요", key = "recipe"),
    )

    fun finished() = listOf(
        Mission(
            "fx-done1", CLUB_TITLE, MState.Done, clubSteps, 9, clubPhases, listOf("club.example"), listOf("web", "form", "mem:id"), ago = "9분 전", key = "club",
            res = Res.Rows("신청이 접수됐어요", listOf("접수번호" to "SAMPLE-0042", "이름" to "홍길동", "인원" to "2명")),
        ),
        Mission(
            "fx-done2", NEWS_TITLE, MState.Done, newsSteps, 5, newsPhases, listOf("news.example"), listOf("web", "sum"), ago = "3분 전", key = "news",
            res = Res.Summary(
                listOf("시크릿 탭은 방문 기록과 쿠키를 남기지 않아요.", "방문한 사이트와 네트워크에서는 여전히 볼 수 있어요.", "다운로드한 파일과 북마크는 남아요."),
                "시크릿 모드가 지켜 주는 것과 못 지켜 주는 것",
            ),
        ),
        Mission(
            "fx-done3", DINNER_TITLE, MState.Done, dinnerSteps, 8, dinnerPhases, listOf("recipes.example"), listOf("web", "pick", "mem:spice", "mem:quick"), ago = "50분 전", key = "dinner",
            res = Res.Items("장보기 목록 · 토마토 달걀볶음", listOf("토마토 2개", "달걀 3개", "대파 1대", "소금 약간", "식용유 1큰술", "설탕 1/2작은술")),
        ),
    )

    /** The mission a lock-screen notification points at, and the one the detail sheet shows. */
    fun detail(): Mission = finished()[0]

    /** The route the Mac window shows in the "where" sheet. */
    const val MAC_NOTE = "3/9 · 입력하는 중 · 확인이 필요하면 폰으로 알려요"
}

/** The cards of the Sid pane for each scene that shows it. */
internal fun threadFor(scene: Scene): List<Th> {
    val hello = Th.Hello(3, listOf("한 접시 모임 신청", "저녁 메뉴 정하기", "“시크릿 모드” 글"))
    return when (scene) {
        Scene.Pass -> listOf(hello, Th.User("한 접시 모임 신청해 줘"), Th.Pass(AgData.clubPass()))
        Scene.PassLater, Scene.Where -> listOf(hello, Th.User("매일 아침 새벽신문 시크릿 기사 요약해 줘"), Th.Pass(AgData.newsPass(When.Daily, Dev.Cloud)))
        else -> listOf(hello)
    }
}
