## Projects and Folders: the Project view, Folder rows and menus, Folder modes and where a Folder is on this Machine.

# The Folder menu's Read and write choice, under its name.
projects-mode-read-write-detail = 에이전트가 폴더의 파일을 읽고 변경할 수 있어요.
# The Folder menu's Read only choice, under its name.
projects-mode-read-only-detail = 에이전트가 폴더의 파일을 읽을 수 있지만 변경할 수는 없어요.
# Why a Task can't make one of its Project's Folders read and write.
projects-mode-project-keeps-read-only = 이 프로젝트에서는 이 폴더를 읽기 전용으로 사용해요.
# The error shown when the daemon refused to make a Folder read and write.
projects-mode-switch-failed-read-write = 폴더를 읽기 및 쓰기로 변경하지 못했어요
# The error shown when the daemon refused to make a Folder read only.
projects-mode-switch-failed-read-only = 폴더를 읽기 전용으로 변경하지 못했어요

# Under an unmapped Folder's name.
projects-folder-not-here = 이 기기에 없음
# Under an unmapped Folder's name when it was attached on another Machine. $machine is that Machine's name.
projects-folder-not-here-attached-on = 이 기기에 없음 · { $machine } 기기에서 첨부
# The composer's warning about one Folder with no path here. $name is the Folder's name.
projects-folder-warning-one = { $name } 폴더가 이 기기에 없어요.
# The composer's warning about several Folders with no path here. $names is a comma-separated list, $last the final name.
projects-folder-warning-many = { $names } 및 { $last } 폴더가 이 기기에 없어요.

# The confirmation before deleting a Project says what goes with it.
projects-delete-note = 프로젝트의 지침과 메모리가 삭제돼요. 작업은 프로젝트에 속하지 않은 상태로 남아요.
# The confirmation's question before deleting a Project. $name is the Project's name.
projects-delete-question = '{ $name }' 프로젝트를 삭제할까요?

## The Folder chips and buttons in a Task's context line.

# The context line's button that attaches a Folder, shown with its label when the line has no Folder to read beside it.
projects-folder-add = 폴더 추가
# The tooltip of the button that attaches a Folder.
projects-folder-attach = 폴더 첨부
# The tooltip and label of the button that opens the Task's Scratch. The Scratch isn't a Folder, so the words don't call it one.
projects-open-scratch = 작업 전용 공간 열기
# The tooltip of the arrow beside it, which opens the Task's other places.
projects-open-place = 이 작업의 폴더 열기
# A Folder chip's note when the Folder comes from the Task's Project. $project is the Project's name.
projects-folder-from-project = { $project } 프로젝트에서 가져옴
# A line of a Folder chip's tooltip. $path is where the Folder was attached.
projects-folder-attached-as = { $path } 경로로 첨부함
# A line of a Folder chip's tooltip. $machine is the Machine it was attached on.
projects-folder-attached-on = { $machine } 기기에서 첨부함
# The button on a Folder chip that forgets where the Folder is on this Machine; keep it short.
projects-folder-forget = 경로 연결 해제
# The tooltip of that button.
projects-folder-forget-tip = 이 기기에서 이 경로의 연결 해제
# The tooltip of the button that detaches a Folder from a Task.
projects-folder-detach-tip = 이 폴더 분리

# The tooltip of the button that opens an attached Folder's menu.
projects-mode-tooltip = 읽기 및 쓰기 또는 읽기 전용

## The Project view: its tabs' sections.

# The placeholder of the box a Project is renamed in.
projects-name-placeholder = 프로젝트 이름
# The button beside a list that couldn't be read; keep it short.
projects-try-again = 다시 시도
# What the Instructions section says when it couldn't be read.
projects-read-failed-instructions = 지침을 읽지 못했어요.
# What the Memory section says when it couldn't be read.
projects-read-failed-memory = 메모리를 읽지 못했어요.
# What the Outputs section says when it couldn't be read.
projects-read-failed-outputs = 결과 파일을 읽지 못했어요.
# The Project header's button that starts a Task; keep it short.
projects-new-task = 새 작업
# The tooltip of that button.
projects-new-task-tip = 이 프로젝트의 폴더와 지침으로 새 작업을 시작해요
# The tooltip of the Project header's menu button.
projects-actions = 프로젝트 메뉴

## The Instructions and Memory sections.

# What the Instructions section says while they are empty.
projects-instructions-empty = 아직 지침이 없어요. 이 프로젝트에서 에이전트가 어떻게 일해야 하는지 적어 주세요. 결과물을 읽을 사람, 유의할 점, 피할 행동 등을 적을 수 있어요.
# The Instructions section's heading.
projects-instructions-heading = 지침
# The line under the Instructions heading. Keep CLAUDE.md as it is.
projects-instructions-line = Claude Code, Codex, Pi 모두 이 프로젝트의 모든 작업에서 이 지침을 따라요. 지침은 프로젝트의 CLAUDE.md 파일에 있어요.
# The button that opens the Instructions in the user's editor.
projects-edit-in-editor = 편집기에서 편집
# The Memory section's heading.
projects-memory-heading = 메모리
# The Connectors section's heading.
projects-connectors-heading = 커넥터
# The note under a cut Instructions preview.
projects-instructions-truncated = 앞부분만 표시해요. 전체 내용을 보려면 편집기에서 여세요.

## The Outputs section.

# What the Outputs section says while it is empty.
projects-outputs-empty = 아직 결과 파일이 없어요. 이 프로젝트의 작업에서 생성하거나 변경한 파일이 여기에 표시돼요.
# The Outputs section's heading.
projects-outputs-heading = 결과 파일
# The line under the Outputs heading.
projects-outputs-line = 이 프로젝트의 작업에서 생성하거나 변경한 파일이에요. 최근에 변경한 파일부터 표시돼요. 파일을 마우스 오른쪽 버튼으로 클릭하면 옵션을 볼 수 있어요.

## The Tasks section.

# What the Tasks section says while it is empty.
projects-tasks-empty = 이 프로젝트에 아직 작업이 없어요. 새 작업을 선택해 시작하세요.
# How many Tasks the Project's list shows. $count is the number.
projects-tasks-summary = 작업 { $count }개 · 최근 활동순
# The switch that lists the archived Tasks too. $count is how many are archived.
projects-show-archived = 보관된 항목 보기 ({ $count }개)
# The tag on an archived Task; keep it short.
projects-archived = 보관됨

## The Automations section.

# What the Automations section says while it is empty.
projects-automations-empty = 이 프로젝트에서 실행되는 자동화가 아직 없어요.
# The Automations section's heading.
projects-automations-heading = 자동화
# The line under the Automations heading.
projects-automations-line = 이 프로젝트에서 실행되는 자동화예요. 실행할 때마다 프로젝트에 작업이 생겨요.
# What an Automation row says when it never ran.
projects-automation-no-runs = 실행 기록 없음
# What an Automation row says about its last Run. $when is a relative time such as "2 hours ago".
projects-automation-last-run = 마지막 실행 { $when }
# The tooltip of an Automation's switch while it is on.
projects-automation-pause-tip = 트리거를 일시 중지해요. 지금 실행은 계속 사용할 수 있어요.
# The tooltip of an Automation's switch while it is off.
projects-automation-resume-tip = 트리거가 다시 실행을 시작하도록 허용
# The tooltip of the button that starts a new Automation in this Project.
projects-new-automation-tip = 이 프로젝트에서 실행되는 자동화를 만들어요

## The Folders section.

# What the Folders section says while it is empty.
projects-folders-empty = 아직 폴더가 없어요. 폴더를 첨부하면 프로젝트의 모든 작업에서 해당 폴더의 파일을 사용할 수 있어요.
# The Folders section's heading.
projects-folders-heading = 폴더
# The line under the Folders heading.
projects-folders-line = 이 프로젝트의 모든 작업에서 각 작업의 폴더와 함께 이 폴더를 사용할 수 있어요.
# The button that maps a Folder to a path on this Machine; keep it short.
projects-folder-map = 경로 연결…
# The tooltip of that button.
projects-folder-map-tip = 이 기기에서 이 폴더가 있는 위치 선택
# The button that takes a Folder away from the Project; keep it short.
projects-folder-detach = 분리
# The tooltip of that button.
projects-folder-detach-project-tip = 분리하면 프로젝트의 작업에서 이 폴더에 접근할 수 없어요
# The tooltip of the button that attaches a Folder to every Task in the Project.
projects-folder-attach-project-tip = 첨부하면 이 프로젝트의 모든 작업에서 폴더에 접근할 수 있어요

## The Ensemblr section.

# The heading over the Ensemblr setting for this Project's Tasks.
projects-ensemblr-heading = 이 프로젝트의 작업에 적용

## The Project view's tab bar and summary line.

# A Project tab's name in the bar; keep it short.
projects-tab-tasks = 작업
# A Project tab's name in the bar; keep it short.
projects-tab-outputs = 결과 파일
# A Project tab's name in the bar; keep it short.
projects-tab-folders = 폴더
# A Project tab's name in the bar; keep it short.
projects-tab-automations = 자동화
# A Project tab's name in the bar; keep it short.
projects-tab-instructions = 지침
# A Project tab's name in the bar; keep it short.
projects-tab-memory = 메모리
# A Project tab's name in the bar; keep it short.
projects-tab-connectors = 커넥터
# A Project tab's name in the bar; keep it short.
# Same as English.
projects-tab-ensemblr = Ensemblr
# The line under a Project's name. $folders is how many Folders, $tasks how many Tasks (archived ones don't count), $automations how many Automations. A count of none starts with a capital only at the line's start in English.
projects-summary = { $folders ->
    [0] 폴더 없음
   *[other] 폴더 { $folders }개
} · { $tasks ->
    [0] 작업 없음
   *[other] 작업 { $tasks }개
} · { $automations ->
    [0] 자동화 없음
   *[other] 자동화 { $automations }개
}

## The Memory section.

# What the Memory section says when nothing is remembered yet.
projects-memory-empty = 아직 메모리가 없어요. 이 프로젝트의 작업에서 새로 알게 된 내용을 여기에 저장하고, 모든 에이전트가 읽을 수 있어요.
# What the Memory section says under its title.
projects-memory-line = 이 프로젝트의 작업에서 기억하는 내용이에요. 작업을 실행한 에이전트와 관계없이 Claude Code, Codex, Pi 모두 이 내용을 읽고 추가할 수 있어요.
# The question before deleting a Memory file. $name is the file's name.
projects-memory-delete-question = 메모리에서 '{ $name }' 항목을 삭제할까요?
# What deleting a Memory file takes with it.
projects-memory-delete-note = 삭제하면 어떤 에이전트를 사용하든 이 프로젝트의 작업에서 해당 내용을 기억하지 못해요. 색인의 항목도 삭제돼요. 되돌릴 수 없어요.
# What the Memory section calls the index file.
projects-memory-index = 색인

## The question before detaching a Folder from a Project.

# The question's title. $folder is the Folder's name, $project the Project's.
projects-detach-question = '{ $project }' 프로젝트에서 '{ $folder }' 폴더를 분리할까요?
# What detaching does when no Task is in the Project.
projects-detach-losing-none = 아직 이 폴더를 사용하는 작업이 없어요. 새 작업에도 제공되지 않아요.
# What detaching does to the Project's only Task.
projects-detach-losing-one = 프로젝트의 작업 1개가 이 폴더에 접근할 수 없게 돼요.
# What detaching does when all the Project's Tasks lose the Folder. $count
# is how many Tasks.
projects-detach-losing-many = 프로젝트의 작업 { $count }개가 이 폴더에 접근할 수 없게 돼요.
# What detaching does when the Project has Tasks and none of them loses
# the Folder.
projects-detach-losing-nobody = 프로젝트의 어떤 작업도 이 폴더에 대한 접근 권한을 잃지 않아요.
# What detaching does when one of several Tasks loses the Folder.
projects-detach-losing-some-one = 프로젝트의 작업 중 1개가 이 폴더에 접근할 수 없게 돼요.
# What detaching does when some Tasks lose the Folder. $count is how many.
projects-detach-losing-some-many = 프로젝트의 작업 중 { $count }개가 이 폴더에 접근할 수 없게 돼요.
# What happens to the only Task that loses the Folder when it is working.
projects-detach-busy-only = 작업이 실행 중이라 바로 중지돼요.
# What happens when one of the Tasks that lose the Folder is working.
projects-detach-busy-one = 이 중 작업 1개가 실행 중이라 바로 중지돼요.
# What happens when several of those Tasks are working. $busy is how many.
projects-detach-busy-many = 이 중 작업 { $busy }개가 실행 중이라 바로 중지돼요.
# What happens to the files.
projects-detach-nothing-deleted = 폴더와 파일은 원래 위치에 그대로 남아요.

# The line under the Ensemblr setting's heading.
projects-ensemblr-line = 작업에서 별도로 변경하지 않으면 이 프로젝트의 모든 작업에 적용돼요. 작업에서 사용하려면 아래에 Ensemblr 프로젝트도 연결해야 해요.
