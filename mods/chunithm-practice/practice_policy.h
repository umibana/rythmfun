#pragma once
#include <cstdint>
namespace practice {
// The native attempt number remains owned by the game. Only this allowance is new.
struct Credit {
    uintptr_t owner=0, data=0, song=0;
    unsigned raw=0, song_raw=0, completed=0;
    bool valid=false, armed=false, finished=false;
    void observe(uintptr_t current_owner,uintptr_t current_data,unsigned current_raw,bool normal) {
        if(!normal||!current_owner||!current_data) {*this=Credit{};return;}
        if(owner!=current_owner||data!=current_data||current_raw<raw) {
            *this=Credit{};owner=current_owner;data=current_data;
            valid=current_raw==0;
        }
        raw=current_raw;
    }
    void arm(uintptr_t music,unsigned attempt) {
        if(!valid||!music||attempt!=raw)return;
        if(armed&&song==music&&song_raw==attempt)return;
        song=music;song_raw=attempt;armed=true;finished=false;
    }
    void finish(bool all_notes,bool skipped) {
        if(!valid||!armed||finished)return;
        finished=true;
        if(all_notes&&!skipped&&completed<4)++completed;
    }
    bool end(bool native_end) const {
        return valid&&armed&&finished?completed>=4:native_end;
    }
};
}
