/**************************************************************
 *
 * Licensed to the Apache Software Foundation (ASF) under one
 * or more contributor license agreements.  See the NOTICE file
 * distributed with this work for additional information
 * regarding copyright ownership.  The ASF licenses this file
 * to you under the Apache License, Version 2.0 (the
 * "License"); you may not use this file except in compliance
 * with the License.  You may obtain a copy of the License at
 *
 *   http://www.apache.org/licenses/LICENSE-2.0
 *
 * Unless required by applicable law or agreed to in writing,
 * software distributed under the License is distributed on an
 * "AS IS" BASIS, WITHOUT WARRANTIES OR CONDITIONS OF ANY
 * KIND, either express or implied.  See the License for the
 * specific language governing permissions and limitations
 * under the License.
 *
 *************************************************************/



// MARKER(update_precomp.py): autogen include statement, do not remove
#include "precompiled_sw.hxx"

#include <stdio.h>			// getchar

//#include "defs.hxx"
#include <tools/solar.h>			// sal_uInt8
//#include "wwscan.hxx"	// aWwStor
#include "ww8dout.hxx"
#include <tools/stream.hxx>

#include <sot/storage.hxx>

extern SvStorageStreamRef xStrm;
extern SvStorageStreamRef xTableStream;
extern SvStorageStreamRef xDataStream; 	// ist bei Ver6-7 mit xStrm identisch,
void DumpSprms( sal_uInt8 nVersion, SvStream& rSt, short nLen );

ostream* pOut = 0;

#define DumpVer8

//-----------------------------------------
// 			Streams
//-----------------------------------------


static int level = 0;
static long lastpos = -1;

ostream& __cdecl endl1( ostream& s ){
//ostream& endl1( ostream& s ) {
	s << endl;
	return s;
}

ostream&  __cdecl hex2( ostream& s ) {
	s.width( 2 ); s.fill( (const char)250 );
	s << hex;
	return s;
}

ostream&  __cdecl hex4( ostream& s ) {
	s.width( 4 ); s.fill( (const char)250 );
	s << hex ;
	return s;
}

ostream&  __cdecl hex6( ostream& s ) {
	s.width( 6 ); s.fill( (const char)250 );
	s << hex ;
	return s;
}

ostream&  __cdecl hex8( ostream& s ) {
	s.width( 8 ); s.fill( (const char)250 );
	s << hex ;
	return s;
}

ostream&  __cdecl dec2( ostream& s ) {
	s << dec;
	s.width( 0 ); s.fill( 0 );
	return s;
}

ostream&  __cdecl filepos( ostream& s, SvStream& rSt ) {
	long pos = rSt.Tell();

	if ( pos != lastpos ){
#ifndef DumpVer8
		if( &rSt == &xStrm )
			s << "D";
		else
			s << "T";
#endif
		s.width( 6 );
		s.fill( (const char)250 );
		s << hex << pos << dec << ' ';
		s.width( 0 ); s.fill( 0 );
		lastpos = pos;
	}else{
#ifndef DumpVer8
		s << "        ";
#else
		s << "       ";
#endif
	}
	return s;
}

ostream&  __cdecl indent( ostream& s, SvStream& rSt ) {
	filepos( s, rSt );
	for( int i = 0; i < level; i++ ) s << "  ";
	return s;
}

ostream&  __cdecl indent1( ostream& s ) {
	for( int i = 0; i < level; i++ ) s << "  ";
	return s;
}

ostream&  __cdecl indent2( ostream& s ) {
#ifndef DumpVer8
	s << "        " << indent1;
#else
	s << "       " << indent1;
#endif
	return s;
}

ostream&  __cdecl begin( ostream& s, SvStream& rSt  ) { indent( s, rSt ) << "BEGIN "; level++; return s; }

// begin1 ohne indent
ostream&  __cdecl begin1( ostream& s ) { s << "BEGIN "; level++; return s; }

// begin2 ohne Nummer
ostream&  __cdecl begin2( ostream& s ) { s << indent2 << "BEGIN "; level++; return s; }

ostream&  __cdecl end( ostream& s, SvStream& rSt  ) { level--; return indent( s, rSt ) << "END "; }

// end1 ohne filepos
ostream&  __cdecl end1( ostream& s ) { level--; return s << indent1 << "END "; }

// end2 ohne Nummer
ostream&  __cdecl end2( ostream& s ) { level--; return s << indent2 << "END "; }

//-----------------------------------------
//			Ausgabe-Funktionen
//-----------------------------------------











