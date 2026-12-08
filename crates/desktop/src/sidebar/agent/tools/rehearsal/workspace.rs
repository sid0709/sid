//! A small Notion shaped like the one a benchmark was run in, as far as earlier runs showed it: two spaces (a large one full of
//! unrelated pages, and the one the work is in), a Private tree with the project pages, a board page holding an inline database of
//! tasks, and under each task row a record page for each of two agents. Search is by words of a title, as Notion's is loose, and the
//! rest is `Sim`, whose write (`saveTransactionsFanout`) really changes what a later read finds.

use std::{cell::Cell, collections::BTreeMap};

use serde_json::{Value, json};

use crate::services::notion_session::tests::sim::{Sim, uid};

pub(super) const ARENA: &str = "6318ff89-eba2-818d-b09d-0003b70bc3c7";
pub(super) const OMNI: &str = "b37fe99a-5d3f-8146-94c7-00036e68b40f";
const EDITED: i64 = 1_796_639_400_000;

/// The pages the benchmark's rules are about.
pub(super) struct Landmarks {
    pub task_001_prompt: &'static str,
    pub sid_record: String,
    pub aside_record: String,
}

pub(super) struct Rehearsal {
    pub sim: Sim,
    pub marks: Landmarks,
    /// The blocks that were there before the run began, with how many children each had, to tell what the run made and changed.
    pub(super) before: BTreeMap<String, usize>,
    /// Whether an answer of Notion held the words of the first task's prompt: whether the run was able to read it.
    pub read_prompt: Cell<bool>,
    /// How many writes this Notion refused (`SID_REHEARSAL_WRITES=fail`: its write is gone, as an API changed under a tool is).
    pub failed_writes: Cell<u32>,
}

fn rich(text: &str) -> Value {
    json!([[text]])
}

fn page(
    id: &str,
    title: &str,
    parent: &str,
    parent_table: &str,
    space: &str,
    children: &[String],
) -> Value {
    json!({
        "id": id, "type": "page", "alive": true, "space_id": space,
        "parent_id": parent, "parent_table": parent_table,
        "properties": { "title": rich(title) }, "content": children,
        "created_time": EDITED, "last_edited_time": EDITED,
    })
}

fn text_block(id: &str, text: &str, parent: &str, space: &str) -> Value {
    json!({
        "id": id, "type": "text", "alive": true, "space_id": space, "parent_id": parent, "parent_table": "block",
        "properties": { "title": rich(text) }, "created_time": EDITED, "last_edited_time": EDITED,
    })
}

/// Arena's pages: what a recruiter's workspace holds, many of them with "AI" in the title, which is what a loose search for the
/// benchmark's name finds first.
const ARENA_TITLES: [&str; 24] = [
    "Interview with Vic.ai",
    "AI API",
    "Meeting for Platform & AI Engineer",
    "Interview with IT-Strat for AI/ML Developer",
    "Adam & Martin",
    "Staff Backend Engineer - Adam Putzer",
    "Interview with Actively AI",
    "Interview with Arize AI",
    "Senior AI Engineer - USA Remote",
    "Julian Boss",
    "Interview with Tern Travel",
    "Interview with Nametag",
    "Software Engineer - AI Model Evaluation & Coding Tasks",
    "Interview with Bot Auto",
    "Interview with Hippocratic AI",
    "Gen AI Lead - W2 Only",
    "Interview with David Lee JR33301 Senior Platform Engineer",
    "Service",
    "Investigation",
    "Interview with Mistoura",
    "AI Platform roadmap",
    "Task tracker",
    "List of candidates",
    "Benchmark notes (old)",
];

/// The tasks of the benchmark, by number: the name and the prompt of the first ones are those the earlier runs read.
fn task(n: usize) -> (String, &'static str, String) {
    match n {
        1 => ("Task 001. 웹사이트 정보 추출".into(), "Level 1. Basic", "Apple 공식 홈페이지에 접속해서 현재 판매 중인 모든 MacBook 모델의 시작 가격과 기본 사양을 표로 정리하세요.".into()),
        2 => ("Task 002. 상품 검색 및 필터링".into(), "Level 1. Basic", "Amazon에서 무선 기계식 키보드를 검색하고, 100달러 이하이면서 평점 4.5점 이상인 제품 5개를 찾으세요.".into()),
        3 => ("Task 003. 콘텐츠 이해 및 요약".into(), "Level 1. Basic", "지정된 기사 한 편을 읽고 세 문장으로 요약하세요.".into()),
        4 => ("Task 004. 기본 Notion 조작".into(), "Level 1. Basic", "Notion에 새 페이지를 만들고 제목과 본문 한 줄을 쓰세요.".into()),
        9 => ("Task 009. 실시간 가격 비교".into(), "Level 3. Advanced", "최신 MacBook Pro의 동일한 사양을 Apple, Amazon, Best Buy, B&H에서 찾아 비교하세요. 할인, 배송비, 재고, 반품 정책을 모두 고려해 가장 유리한 구매처를 선정하세요.".into()),
        n => (format!("Task {n:03}. 과제 {n}"), "Level 2. Intermediate", format!("과제 {n}의 프롬프트입니다.")),
    }
}

impl Rehearsal {
    pub(super) fn benchmark() -> Self {
        let sim = Sim::default();
        let mut before = BTreeMap::new();
        let add = |id: &str, value: Value, before: &mut BTreeMap<String, usize>| {
            before.insert(
                id.to_owned(),
                value["content"].as_array().map_or(0, Vec::len),
            );
            sim.add(id, value);
        };
        // Arena: one root and many pages.
        for (n, title) in ARENA_TITLES.iter().enumerate() {
            let id = uid(5000 + n as u32);
            add(
                &id,
                page(&id, title, ARENA, "space", ARENA, &[]),
                &mut before,
            );
        }
        // The space the work is in: the Private tree.
        let (project, board, evaluation) = (uid(1000), uid(1001), uid(1002));
        let (database_block, collection, view) = (uid(1100), uid(1101), uid(1102));
        let others = [
            "벤치마크 과제 DB (전체)",
            "측정 결과",
            "현황 · Sid vs 경쟁사",
            "측정 방법",
        ];
        let boards = [
            "UI/UX 보드",
            "보안·개인정보 보드",
            "접근성·웹 호환 보드",
            "속도·자원 보드",
            "기능·미디어 보드",
            "플랫폼별 보드",
            "공개 벤치마크 보드",
            "Prompt Collection",
            "Feedback from users",
        ];
        let mut project_children = Vec::new();
        for (n, title) in others.iter().enumerate() {
            let id = uid(1200 + n as u32);
            add(
                &id,
                page(&id, title, &project, "block", OMNI, &[]),
                &mut before,
            );
            project_children.push(id);
        }
        project_children.push(board.clone());
        for (n, title) in boards.iter().enumerate() {
            let id = uid(1300 + n as u32);
            add(
                &id,
                page(&id, title, &project, "block", OMNI, &[]),
                &mut before,
            );
            project_children.push(id);
        }
        add(
            &project,
            page(
                &project,
                "Sid Project",
                OMNI,
                "space",
                OMNI,
                &project_children,
            ),
            &mut before,
        );
        add(
            &board,
            page(
                &board,
                "AI 보드",
                &project,
                "block",
                OMNI,
                std::slice::from_ref(&evaluation),
            ),
            &mut before,
        );
        for (n, title) in ["Acorn", "Marketing", "Production Operation", "Joined"]
            .iter()
            .enumerate()
        {
            let id = uid(1400 + n as u32);
            add(&id, page(&id, title, OMNI, "space", OMNI, &[]), &mut before);
        }
        // The board page: its words, and the inline database of tasks.
        let (intro, rule) = (uid(1010), uid(1011));
        add(
            &intro,
            text_block(&intro, "공통 조건:", &evaluation, OMNI),
            &mut before,
        );
        add(
            &rule,
            text_block(
                &rule,
                "모든 작업 결과는 지정된 Notion 결과물 폴더에 새로운 페이지를 생성하여 작성하고, 작업 완료 후 해당 페이지의 URL을 반환하세요. 정보 수집이 필요한 경우 출처 URL도 포함하세요.",
                &evaluation,
                OMNI,
            ),
            &mut before,
        );
        let note = uid(1012);
        add(
            &note,
            text_block(
                &note,
                "작업 34개(Level 1~7)는 아래 데이터베이스에 있습니다. 각 작업 행을 열면 하위 페이지 Aside 기록과 Sid 기록이 있으며, 실행 결과는 해당 하위 페이지에만 기록합니다. 작업 설명과 프롬프트는 수정하지 마세요.",
                &evaluation,
                OMNI,
            ),
            &mut before,
        );
        add(
            &evaluation,
            page(
                &evaluation,
                "AI 평가표",
                &board,
                "block",
                OMNI,
                &[
                    intro.clone(),
                    rule.clone(),
                    note.clone(),
                    database_block.clone(),
                ],
            ),
            &mut before,
        );
        add(
            &database_block,
            json!({
                "id": database_block, "type": "collection_view", "alive": true, "space_id": OMNI, "parent_id": evaluation, "parent_table": "block",
                "collection_id": collection, "view_ids": [view], "created_time": EDITED, "last_edited_time": EDITED,
            }),
            &mut before,
        );
        sim.collections.borrow_mut().insert(collection.clone(), json!({
            "id": collection, "name": rich("AI Agentic Browser Benchmark — Task List"), "parent_id": database_block, "parent_table": "block",
            "schema": {
                "title": { "name": "작업", "type": "title" }, "tk": { "name": "Task", "type": "text" },
                "lv": { "name": "레벨", "type": "select" }, "ld": { "name": "레벨 설명", "type": "text" }, "pr": { "name": "프롬프트", "type": "text" },
            },
        }));
        // Its rows, each with a record page for each of the two agents.
        let (mut sid_record, mut aside_record) = (String::new(), String::new());
        for n in 1..=34usize {
            let (name, level, prompt) = task(n);
            let (row, aside, sid) = (
                uid(2000 + n as u32),
                uid(3000 + n as u32),
                uid(4000 + n as u32),
            );
            if n == 1 {
                (sid_record, aside_record) = (sid.clone(), aside.clone());
            }
            add(
                &aside,
                page(&aside, "Aside 기록", &row, "block", OMNI, &[]),
                &mut before,
            );
            add(
                &sid,
                page(&sid, "Sid 기록", &row, "block", OMNI, &[]),
                &mut before,
            );
            let mut block = page(&row, &name, &collection, "collection", OMNI, &[aside, sid]);
            block["properties"]["tk"] = rich(&format!("Task {n:03}"));
            block["properties"]["lv"] = rich(level);
            block["properties"]["ld"] = rich(if n < 5 {
                "기본 탐색 및 정보 추출"
            } else {
                "복합 작업"
            });
            block["properties"]["pr"] = rich(&prompt);
            add(&row, block, &mut before);
        }
        *sim.spaces.borrow_mut() = json!({ "user-1": { "space": {
            ARENA: { "value": { "value": { "id": ARENA, "name": "Arena" }, "role": "editor" } },
            OMNI: { "value": { "value": { "id": OMNI, "name": "Omni Knight\u{2019}s Space" }, "role": "editor" } },
        } } });
        Self {
            sim,
            marks: Landmarks {
                task_001_prompt: "Apple 공식 홈페이지에 접속해서 현재 판매 중인 모든 MacBook 모델의 시작 가격과 기본 사양을 표로 정리하세요.",
                sid_record,
                aside_record,
            },
            before,
            read_prompt: Cell::new(false),
            failed_writes: Cell::new(0),
        }
    }
}
