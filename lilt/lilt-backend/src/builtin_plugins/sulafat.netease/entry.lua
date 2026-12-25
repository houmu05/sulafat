-- Sulafat's own NetEase Cloud Music gateway (Lazer Lua API v1 subset).
-- It uses NetEase's public web endpoints, maps them to Sulafat's gateway
-- contract, and keeps cookies in this plugin's isolated host.storage.
-- No code from the closed-source lazer.netease plugin is included.

local UA = "Mozilla/5.0 (Windows NT 10.0; Win64; x64) AppleWebKit/537.36 (KHTML, like Gecko) Sulafat/0.3 Safari/537.36"
local BASE = "https://music.163.com"
local COOKIE_KEY = "cookie"

local function auth_headers(cookie)
    local headers = {
        ["User-Agent"] = UA,
        ["Referer"] = "https://music.163.com/",
        ["Accept"] = "application/json, text/plain, */*",
    }
    if cookie and cookie ~= "" then
        headers["Cookie"] = cookie
    end
    return headers
end

local function request_json(path, cookie)
    local ok, response = pcall(host.http, {
        url = BASE .. path,
        method = "GET",
        headers = auth_headers(cookie),
    })
    if not ok then
        return nil, { message = tostring(response) }
    end
    local status = tonumber(response.status) or 0
    local decoded = nil
    local decode_ok, value = pcall(host.json_decode, response.body)
    if decode_ok then decoded = value end
    if status < 200 or status >= 300 then
        local code = nil
        if type(decoded) == "table" and type(decoded.code) == "number" then code = decoded.code end
        return nil, { message = "NetEase returned an error", httpStatus = status, code = code }
    end
    if type(decoded) ~= "table" then
        return nil, { message = "NetEase response was not JSON" }
    end
    if decoded.code ~= nil and tonumber(decoded.code) ~= 200 then
        return nil, { message = "NetEase rejected the request", code = tonumber(decoded.code), httpStatus = status }
    end
    return decoded
end

local function artist_names(song)
    local result = {}
    for _, artist in ipairs(song.artists or {}) do
        if type(artist.name) == "string" and artist.name ~= "" then
            table.insert(result, { name = artist.name })
        end
    end
    return result
end

local function album_name(song)
    local album = song.album
    if type(album) == "table" and type(album.name) == "string" and album.name ~= "" then
        return album.name
    end
    return "未知专辑"
end

local function fetch_covers(songs, cookie)
    local ids = {}
    for _, song in ipairs(songs) do
        if song.id ~= nil then table.insert(ids, tostring(song.id)) end
    end
    local covers = {}
    if #ids == 0 then return covers end
    local list = "[" .. table.concat(ids, ",") .. "]"
    local data = request_json("/api/song/detail/?ids=" .. host.url_encode(list), cookie)
    if type(data) ~= "table" then return covers end
    for _, detail in ipairs(data.songs or {}) do
        if detail.id ~= nil and type(detail.album) == "table" and type(detail.album.picUrl) == "string" then
            covers[tostring(detail.id)] = detail.album.picUrl
        end
    end
    return covers
end

local function search(args)
    local query = ""
    if type(args.query) == "string" then query = args.query end
    query = query:match("^%s*(.-)%s*$") or ""
    if query == "" then return { error = { message = "empty query", code = 400 } } end
    local limit = tonumber(args.limit) or 20
    if limit < 1 then limit = 1 end
    if limit > 30 then limit = 30 end
    local offset = tonumber(args.offset) or 0
    if offset < 0 then offset = 0 end
    local cookie = host.storage_get(COOKIE_KEY) or ""
    if type(cookie) ~= "string" then cookie = "" end

    local data, err = request_json(
        "/api/search/get/web?s=" .. host.url_encode(query)
        .. "&type=1&limit=" .. tostring(limit) .. "&offset=" .. tostring(offset),
        cookie
    )
    if not data then return { error = err } end
    local source = (data.result and data.result.songs) or {}
    local covers = fetch_covers(source, cookie)
    local songs = {}
    for _, song in ipairs(source) do
        if song.id ~= nil then
            local id = tostring(song.id)
            local cover = covers[id]
            if not cover and type(song.album) == "table" then cover = song.album.picUrl end
            table.insert(songs, {
                id = id,
                title = song.name or "未知歌曲",
                artists = artist_names(song),
                albumName = album_name(song),
                durationMs = tonumber(song.duration) or 0,
                coverUrl = cover,
            })
        end
    end
    return { songs = songs, albums = {}, artists = {}, playlists = {} }
end

local function lyrics(args)
    local id = tostring(args.id or "")
    if id == "" then return {} end
    local cookie = host.storage_get(COOKIE_KEY) or ""
    local data = request_json("/api/song/lyric?id=" .. host.url_encode(id) .. "&lv=1&kv=1&tv=-1", cookie)
    if type(data) ~= "table" then return {} end
    local lrc = ""
    if type(data.lrc) == "table" and type(data.lrc.lyric) == "string" then
        lrc = data.lrc.lyric
    end
    if lrc == "" then return {} end
    return { { lrc = lrc, source = "netease" } }
end

local function stream(args)
    local id = tostring(args.id or "")
    if id == "" then return { error = { message = "missing song id", code = 400 } } end
    local cookie = host.storage_get(COOKIE_KEY) or ""
    local list = host.url_encode("[" .. id .. "]")
    local data, err = request_json("/api/song/enhance/player/url?ids=" .. list .. "&br=128000", cookie)
    if not data then return { error = err } end
    local item = nil
    if type(data.data) == "table" then item = data.data[1] end
    if type(item) ~= "table" or type(item.url) ~= "string" or item.url == "" then
        local code = nil
        if type(item) == "table" then code = tonumber(item.code) end
        return { error = { message = "This track has no stream URL", code = code or 70 } }
    end
    local url = item.url
    if url:sub(1, 7) == "http://" then
        url = "https://" .. url:sub(8)
    end
    return {
        url = url,
        suffix = item.type or item.encodeType or "mp3",
        headers = {
            ["User-Agent"] = UA,
            ["Referer"] = "https://music.163.com/",
        },
    }
end

local function stored_cookie()
    local cookie = host.storage_get(COOKIE_KEY)
    if type(cookie) ~= "string" then return "" end
    return cookie
end

local function session()
    local cookie = stored_cookie()
    if cookie == "" then return nil end
    local data = request_json("/api/nuser/account/get", cookie)
    if type(data) ~= "table" or type(data.profile) ~= "table" then return nil end
    local profile = data.profile
    local name = profile.nickname or profile.userId
    if type(name) ~= "string" and type(name) ~= "number" then name = "网易云音乐账号" end
    local id = profile.userId or profile.user_id or ""
    return { name = tostring(name), id = tostring(id) }
end

local function login_cookie(args)
    local cookie = ""
    if type(args.cookie) == "string" then cookie = args.cookie:match("^%s*(.-)%s*$") or "" end
    if cookie == "" then return { error = { message = "empty cookie", code = 400 } } end
    host.storage_set(COOKIE_KEY, cookie)
    local account = session()
    if not account then
        host.storage_set(COOKIE_KEY, nil)
        return { error = { message = "cookie was rejected", code = 401, httpStatus = 401 } }
    end
    return { name = account.name, id = account.id }
end

local function logout()
    if host.storage_set then host.storage_set(COOKIE_KEY, nil) end
    return {}
end

return {
    call = function(operation, args)
        args = args or {}
        if operation == "describe" then
            return {
                description = "Sulafat 自有的网易云音乐公开搜索、128 kbps 试听流与歌词网关",
                providers = {
                    {
                        id = "netease",
                        name = "网易云音乐",
                        capabilities = { "search", "lyrics", "stream" },
                    },
                },
            }
        elseif operation == "search" then
            return search(args)
        elseif operation == "lyrics" then
            return lyrics(args)
        elseif operation == "stream" then
            return stream(args)
        elseif operation == "session" then
            return session()
        elseif operation == "loginCookie" then
            return login_cookie(args)
        elseif operation == "logout" then
            return logout()
        end
        error("unsupported operation: " .. tostring(operation))
    end,
}
