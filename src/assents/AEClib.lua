local AEC = {}
local Color = {}
local ColorSequence = {}
ColorSequence.__index = ColorSequence

local function isValidByte(value)
    return type(value) == "number"
        and math.type(value) == "integer"
        and value >= 0
        and value <= 255
end

local function normalizeHex(hex)
    if type(hex) ~= "string" then return nil end
    local cleaned = hex:gsub("^#", ""):upper()
    if not cleaned:match("^%x%x%x%x%x%x$") and not cleaned:match("^%x%x%x%x%x%x%x%x$") then
        return nil
    end
    return "#" .. cleaned
end

function Color.GetRgb(R, G, B)
    if not (isValidByte(R) and isValidByte(G) and isValidByte(B)) then
        return nil
    end
    return string.format("RGB=%d,%d,%d", R, G, B)
end

function Color.GetRgba(R, G, B, A)
    A = A or 255 -- padrão opaco se não informado
    if not (isValidByte(R) and isValidByte(G) and isValidByte(B) and isValidByte(A)) then
        return nil
    end
    return string.format("RGBA=%d,%d,%d,%d", R, G, B, A)
end

function Color.GetHex(code, includeAlpha)
    -- Aceita número inteiro (seu padrão original) ou string hex por conveniência
    if type(code) == "string" then
        return normalizeHex(code)
    end
    if type(code) ~= "number" or math.type(code) ~= "integer" or code < 0 then
        return nil
    end
    if includeAlpha then
        if code > 0xFFFFFFFF then return nil end
        return string.format("#%08X", code)
    end
    if code > 0xFFFFFF then return nil end
    return string.format("#%06X", code)
end

-- Aceita número, "#RRGGBB[AA]", "RGB=r,g,b" e "RGBA=r,g,b,a"
local function resolveColor(value)
    if type(value) == "string" then
        local kind, list = value:match("^(RGBA?)=([%d,]+)$")
        if kind then
            local hex, count = "#", 0
            for part in (list .. ","):gmatch("([^,]*),") do
                local v = tonumber(part, 10)
                if not isValidByte(v) then return nil end
                hex, count = hex .. string.format("%02X", v), count + 1
            end
            if count ~= (kind == "RGB" and 3 or 4) then return nil end
            return hex
        end
    end
    return Color.GetHex(value)
end

-- Lê "<C1#...><C2#...><Cs>". Retorna cores, stopAtEnd; nil se houver tag inválida
local function parseLegacyTags(text)
    if text:gsub("<[^<>]*>", ""):match("%S") then return nil end
    local colors, stop = {}, false
    for body in text:gmatch("<([^<>]*)>") do
        if body == "Cs" then
            stop = true
        else
            local hex = normalizeHex(body:match("^C%d+(#%x+)$"))
            if not hex then return nil end
            colors[#colors + 1] = hex
        end
    end
    return colors, stop
end

--- Cria uma lista sequencial de cores para divisores/gradientes.
-- @param items table|string Lista de cores (0x5BCEFA, "#5BCEFA", "RGB=..", "RGBA=..")
--        e opcionalmente "ColorStop", ou uma string de tags "<C1#...><C2#...><Cs>"
-- @param opts table|nil { maxColors = 12, stopAtEnd = false }
function ColorSequence.new(items, opts)
    opts = opts or {}
    local maxColors = opts.maxColors or 12

    local self = setmetatable({
        colors = {},
        stopAtEnd = opts.stopAtEnd or false,
        maxColors = maxColors,
    }, ColorSequence)

    if type(items) == "string" then
        self:Add(items)
    elseif type(items) == "table" then
        for _, entry in ipairs(items) do
            self:Add(entry) -- entradas inválidas ou além do limite são ignoradas
        end
    end

    return self
end

function ColorSequence:Add(colorCode)
    if colorCode == "ColorStop" or colorCode == "<Cs>" then
        self.stopAtEnd = true
        return self
    end
    if type(colorCode) == "string" and colorCode:match("^%s*<") then
        local colors, stop = parseLegacyTags(colorCode)
        if not colors then return nil, "tags inválidas" end
        if #self.colors + #colors > self.maxColors then
            return nil, "maxColors atingido"
        end
        for _, hex in ipairs(colors) do
            table.insert(self.colors, hex)
        end
        self.stopAtEnd = self.stopAtEnd or stop
        return self
    end
    if #self.colors >= self.maxColors then
        return nil, "maxColors atingido"
    end
    local resolved = resolveColor(colorCode)
    if not resolved then
        return nil, "cor inválida"
    end
    table.insert(self.colors, resolved)
    return self
end

function ColorSequence:Count()
    return #self.colors
end

--- Converte para o formato legado de tags compatíveis: <C1#...><C2#...><Cs>
function ColorSequence:ToLegacyTags()
    local parts = {}
    for i, hex in ipairs(self.colors) do
        parts[#parts + 1] = string.format("<C%d%s>", i, hex)
    end
    if self.stopAtEnd then
        parts[#parts + 1] = "<Cs>"
    end
    return table.concat(parts)
end

--- Retorna faixas proporcionais [0..1] para desenhar o divisor em sequência
function ColorSequence:GetBands()
    local n = #self.colors
    if n == 0 then return {} end
    local bands = {}
    local step = 1 / n
    for i, hex in ipairs(self.colors) do
        bands[i] = {
            index = i,
            color = hex,
            startRatio = (i - 1) * step,
            endRatio = i * step,
        }
    end
    return bands
end

--- Executa um comando puro no SO (Lua padrão, sem dependências externas).
-- @param cmd string Comando a ser executado
-- @param opts table|nil { capture = false, trim = true }
-- @return boolean|string ok_ou_saida, string|nil status_ou_erro, number|nil code
function AEC.Run(cmd, opts)
    if type(cmd) ~= "string" or cmd == "" then
        return false, "comando inválido", -1
    end
    opts = opts or {}

    if opts.capture then
        local handle, err = io.popen(cmd, "r")
        if not handle then
            return false, err or "falha ao abrir pipe", -1
        end
        local output = handle:read("*a") or ""
        local ok, why, code = handle:close()
        if opts.trim ~= false then
            output = output:gsub("%s+$", "")
        end
        return ok and output or false, ok and why or output, code or -1
    end

    local ok, why, code = os.execute(cmd)
    return ok == true or ok == 0, why, code
end

-- Alias curto caso você prefira chamar AEC.Exec
AEC.Exec = AEC.Run

--- Monta os textos de comando que o ArtexExplorer entende (ver command.rs).
-- Cada função só retorna a string; quem executa é o lado Rust.
local Commands = {}

local function clean(arg)
    if arg == nil then return "" end
    if type(arg) ~= "string" or arg:match("[\r\n]") then return nil end
    return arg:match("^%s*(.-)%s*$")
end

local function command(name)
    return function(arg)
        local value = clean(arg)
        if not value then return nil, "argumento inválido" end
        if value == "" then return name end
        return name .. " " .. value
    end
end

-- argumento opcional (sem ele, o Artex abre o prompt ou menu)
Commands.GotoDir = command("gotodir")
Commands.Find = command("find")
Commands.Theme = command("theme")
Commands.Lang = command("lang")

-- argumento obrigatório
local function required(name)
    local build = command(name)
    return function(arg)
        local value = clean(arg)
        if not value or value == "" then return nil, "argumento inválido" end
        return build(value)
    end
end

Commands.FindHere = required("findhere")          -- só a pasta atual
Commands.FindAll = required("findall")            -- inclui subpastas
Commands.Reveal = required("reveal")              -- vai até o item e o seleciona
Commands.ThemeCategory = required("themecategory")

-- negativo sobe, positivo desce
function Commands.Move(delta)
    if math.type(delta) ~= "integer" then return nil, "argumento inválido" end
    return "move " .. delta
end

-- sem argumento
for key, name in pairs({
    First = "first", Last = "last", Hidden = "hidden", ShortPath = "shortpath",
    Mark = "mark", ClearMarks = "clearmarks", Open = "open", Reload = "reload",
    Disks = "disks", AskFind = "askfind", AskGoto = "askgotodir",
    AskCommand = "askcommand", AskArtexCommand = "askartexcommand",
    UpdateMenu = "open-update-menu", UpdateDone = "open-update-done",
    Update = "update", Releases = "open-releases", Restart = "restart",
    CloseMenu = "closemenu",
}) do
    Commands[key] = function() return name end
end

local Config = {
    MaxFloat = 2,           -- ex: 1 = 2.1 | 2 = 2.11 | 3 = 2.111
    DefaultOpen = 0,        -- comentado no .ini (#DefaultOpen = 0)
    Mode = "sys",           -- sys = system | Linux = / | windows = \
    Corner = "+",           -- +----+ (barra superior)
    SelectedFile = ">",     -- * file.exemple
    MultiSelected = "+",
    ShowKeys = 1,           -- 0 = Hide | 1 = ShowA
    BarFill = "█",
    BarEmpty = "░",
    BarWidth = 8,
    Language = "enus",
    DPS = 60,                 -- min 30 | recomendado max 240 | max 999
    AutoRefresh = 500,        -- ms; 0 = desligado
    TerminalTransparency = 1,
    ClosePath = 0,            -- 0 = false | 1 = true
    InlineMode = 1,           -- Ghost Text / Inline Suggestions (efeito do fish)
    SuggestionsMenu = 1,      -- IntelliSense / Popup Menu (TAB)
    Cache = 1,                -- 0 = não usa a pasta Cache | 1 = usa (histórico das sugestões)
    ArtexColorOutput = 0,     -- usa a cor do Artex em vez de colorido no terminal

    TopBar = {
        Left = "{path}",
        Center = nil, -- comentado no .ini (#Center = "")
        Right = "{selected}/{total}",
    },
    BottomBar = {
        Left = nil,   -- comentado no .ini (#Left = "")
        Center = nil, -- comentado no .ini (#Center = "")
        Right = "{OS} | {version}",
    },

    Unselected = {
        Background = "#000000",
        TextColor = "#ffffff",
    },

    Selected = {
        Background = "#ffffff",
        TextColor = "#000000",
    },

    DiskFormat = "{label} {path} <R> {free}/{total}",
    FileFormat = "{Fname} <R> {type} {size} {date} {$Intens + Intens} {bar}{%%}",
}

AEC.Color = Color
AEC.ColorSequence = ColorSequence
AEC.Config = Config
AEC.commands = Commands

return AEC